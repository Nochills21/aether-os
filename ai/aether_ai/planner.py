"""Task planning and execution (V2 groundwork, safe subset enabled).

What this does today: validate a list of proposed actions into typed steps, run
the read-only and reversible ones, stop and ask for approval before anything
consequential, refuse destructive actions in an autonomous plan, suppress
duplicate retries, and record a per-step receipt.

What it does not do: invent plans from a model. `plan_from_actions` takes
structured actions (the model proposes them as JSON tool calls) and refuses
anything it was not given a tool for. Screen control and file writes are not
tools, so a model cannot reach them by asking nicely.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any

from .audit import AuditLog
from .policy import ApprovalError, PolicyEngine, Risk, args_hash
from .tools import Registry, ToolContext, ToolError


@dataclass
class Step:
    index: int
    tool: str
    args: dict[str, Any]
    risk: Risk
    retry: bool = False


@dataclass
class StepOutcome:
    index: int
    tool: str
    status: str  # ok | failed | denied | needs_approval | duplicate | refused
    message: str
    verified: bool | None = None
    data: dict[str, Any] = field(default_factory=dict)


@dataclass
class Report:
    outcomes: list[StepOutcome] = field(default_factory=list)
    stopped_reason: str | None = None

    @property
    def completed(self) -> bool:
        return self.stopped_reason is None and all(o.status == "ok" for o in self.outcomes)

    def summary(self) -> str:
        ok = sum(1 for o in self.outcomes if o.status == "ok")
        return f"{ok}/{len(self.outcomes)} steps ok" + (f"; stopped: {self.stopped_reason}" if self.stopped_reason else "")


class Planner:
    def __init__(self, registry: Registry, policy: PolicyEngine, audit: AuditLog) -> None:
        self.registry = registry
        self.policy = policy
        self.audit = audit

    def plan_from_actions(self, actions: list[dict[str, Any]]) -> list[Step]:
        """Turn model-proposed actions into validated steps, or refuse all of them."""
        steps: list[Step] = []
        for i, action in enumerate(actions):
            if not isinstance(action, dict):
                raise ToolError(f"action {i} is not an object")
            tool = action.get("tool")
            args = action.get("args", {})
            if not isinstance(tool, str) or tool not in self.registry.names():
                raise ToolError(f"action {i}: unknown or missing tool {tool!r}")
            clean = self.registry.validate_args(tool, args)
            spec = self.registry.get(tool)
            steps.append(
                Step(index=i, tool=tool, args=clean, risk=spec.risk, retry=bool(action.get("retry", False)))
            )
        return steps

    def execute(
        self,
        ctx: ToolContext,
        steps: list[Step],
        *,
        approvals: dict[int, str] | None = None,
        stop_on_failure: bool = True,
        autonomous: bool = True,
    ) -> Report:
        approvals = approvals or {}
        report = Report()
        seen: set[str] = set()

        for step in steps:
            key = args_hash(step.tool, step.args)

            # Duplicate protection: a retry loop must not repeat an action.
            if key in seen and not step.retry:
                report.outcomes.append(
                    StepOutcome(step.index, step.tool, "duplicate", "identical action already run; not repeating")
                )
                self.audit.record("plan.duplicate_suppressed", tool=step.tool)
                continue

            # Approval gating.
            if self.policy.requires_approval(step.risk):
                if step.risk is Risk.DESTRUCTIVE and autonomous:
                    report.outcomes.append(
                        StepOutcome(
                            step.index,
                            step.tool,
                            "refused",
                            "destructive actions cannot run as part of an autonomous plan",
                        )
                    )
                    report.stopped_reason = "destructive action refused"
                    self.audit.record("plan.refused_destructive", tool=step.tool)
                    break
                token = approvals.get(step.index)
                if token is None:
                    report.outcomes.append(
                        StepOutcome(step.index, step.tool, "needs_approval", f"approval required: {step.tool}")
                    )
                    report.stopped_reason = "waiting for approval"
                    self.audit.record("plan.needs_approval", tool=step.tool, step=step.index)
                    break
                try:
                    self.policy.consume(token, step.tool, step.args)
                except ApprovalError as exc:
                    report.outcomes.append(StepOutcome(step.index, step.tool, "refused", str(exc)))
                    report.stopped_reason = "approval rejected"
                    self.audit.record("plan.approval_rejected", tool=step.tool, error=str(exc))
                    break

            result = self.registry.invoke(ctx, step.tool, step.args)
            seen.add(key)
            verified = result.data.get("verified")
            outcome = StepOutcome(
                index=step.index,
                tool=step.tool,
                status="ok" if result.ok else "failed",
                message=result.message,
                verified=verified if isinstance(verified, bool) else None,
                data=result.data,
            )
            report.outcomes.append(outcome)

            if not result.ok and stop_on_failure:
                report.stopped_reason = f"step {step.index} failed"
                break

        self.audit.record("plan.finished", steps=len(steps), stopped=report.stopped_reason)
        return report
