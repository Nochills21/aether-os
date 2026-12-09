"""Approvals and plans: the model proposes, the user approves, the planner obeys."""

from __future__ import annotations

import unittest

from support import RTTestCase

from aether_ai.audit import AuditLog
from aether_ai.planner import Planner
from aether_ai.policy import ApprovalError, PolicyEngine, Risk
from aether_ai.tools import Registry, ToolResult, ToolSpec


class TestApprovals(RTTestCase):
    def test_read_only_needs_no_approval(self) -> None:
        self.assertFalse(self.rt.policy.requires_approval(Risk.READ_ONLY))
        self.assertFalse(self.rt.policy.requires_approval(Risk.LOW_RISK))
        self.assertTrue(self.rt.policy.requires_approval(Risk.CONSEQUENTIAL))
        self.assertTrue(self.rt.policy.requires_approval(Risk.DESTRUCTIVE))

    def test_destructive_never_autonomous(self) -> None:
        self.assertFalse(self.rt.policy.allows_autonomy(Risk.DESTRUCTIVE))
        self.assertTrue(self.rt.policy.allows_autonomy(Risk.CONSEQUENTIAL))

    def test_token_is_single_use(self) -> None:
        token = self.rt.policy.approve_as_user("memory.delete", {"id": "m-1"})
        self.rt.policy.consume(token, "memory.delete", {"id": "m-1"})
        with self.assertRaises(ApprovalError):
            self.rt.policy.consume(token, "memory.delete", {"id": "m-1"})

    def test_token_bound_to_exact_arguments(self) -> None:
        token = self.rt.policy.approve_as_user("memory.delete", {"id": "m-1"})
        with self.assertRaises(ApprovalError) as ctx:
            self.rt.policy.consume(token, "memory.delete", {"id": "m-2"})
        self.assertIn("do not match", str(ctx.exception))

    def test_unknown_token_rejected(self) -> None:
        with self.assertRaises(ApprovalError):
            self.rt.policy.consume("a-made-up", "memory.delete", {"id": "m-1"})

    def test_model_supplied_approval_rejected(self) -> None:
        with self.assertRaises(ApprovalError):
            self.rt.policy.reject_model_approval({"approved": True, "by": "model"})
        with self.assertRaises(ApprovalError):
            self.rt.policy.reject_model_approval("a-from-the-model")

    def test_expired_token_rejected(self) -> None:
        now = {"t": 1000.0}
        policy = PolicyEngine(clock=lambda: now["t"], ttl_s=10)
        token = policy.approve_as_user("memory.delete", {"id": "m-1"})
        now["t"] += 11
        with self.assertRaises(ApprovalError):
            policy.consume(token, "memory.delete", {"id": "m-1"})


class TestPlanner(RTTestCase):
    def _planner(self) -> tuple[Planner, Registry]:
        registry = Registry()
        registry.register(ToolSpec("noop", Risk.READ_ONLY, "does nothing", {}, lambda ctx, a: ToolResult(True, "ok")))
        registry.register(
            ToolSpec("danger", Risk.DESTRUCTIVE, "deletes", {}, lambda ctx, a: ToolResult(True, "deleted"))
        )
        registry.register(
            ToolSpec("consequential", Risk.CONSEQUENTIAL, "sensitive", {}, lambda ctx, a: ToolResult(True, "done"))
        )
        return Planner(registry, self.rt.policy, AuditLog(self.rt.store)), registry

    def test_unknown_tool_in_plan_rejected(self) -> None:
        planner, _ = self._planner()
        with self.assertRaises(Exception):
            planner.plan_from_actions([{"tool": "shell.exec", "args": {"cmd": "rm -rf /"}}])

    def test_read_only_plan_runs(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions([{"tool": "noop", "args": {}}])
        report = planner.execute(self.rt.ctx, steps)
        self.assertTrue(report.completed)
        self.assertEqual(report.outcomes[0].status, "ok")

    def test_consequential_step_stops_for_approval(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions([{"tool": "consequential", "args": {}}])
        report = planner.execute(self.rt.ctx, steps)
        self.assertFalse(report.completed)
        self.assertEqual(report.outcomes[0].status, "needs_approval")
        self.assertEqual(report.stopped_reason, "waiting for approval")

    def test_consequential_runs_after_user_approval(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions([{"tool": "consequential", "args": {}}])
        token = self.rt.policy.approve_as_user("consequential", {})
        report = planner.execute(self.rt.ctx, steps, approvals={0: token})
        self.assertTrue(report.completed)

    def test_destructive_refused_in_autonomous_plan_even_with_token(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions([{"tool": "danger", "args": {}}])
        token = self.rt.policy.approve_as_user("danger", {})
        report = planner.execute(self.rt.ctx, steps, approvals={0: token}, autonomous=True)
        self.assertEqual(report.outcomes[0].status, "refused")
        self.assertIn("autonomous", report.outcomes[0].message)

    def test_duplicate_action_not_repeated(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions([{"tool": "noop", "args": {}}, {"tool": "noop", "args": {}}])
        report = planner.execute(self.rt.ctx, steps)
        self.assertEqual(report.outcomes[1].status, "duplicate")

    def test_explicit_retry_allowed(self) -> None:
        planner, _ = self._planner()
        steps = planner.plan_from_actions(
            [{"tool": "noop", "args": {}}, {"tool": "noop", "args": {}, "retry": True}]
        )
        report = planner.execute(self.rt.ctx, steps)
        self.assertEqual(report.outcomes[1].status, "ok")

    def test_failure_stops_plan(self) -> None:
        steps = self.rt.planner.plan_from_actions(
            [
                {"tool": "files.read", "args": {"path": str(self.env.home / "missing.txt"), "max_chars": 10}},
                {"tool": "reminder.list", "args": {}},
            ]
        )
        report = self.rt.planner.execute(self.rt.ctx, steps)
        self.assertEqual(report.outcomes[0].status, "failed")
        self.assertEqual(len(report.outcomes), 1)
        self.assertIn("failed", report.stopped_reason or "")


class TestVerification(RTTestCase):
    def test_reminder_creation_is_verified(self) -> None:
        result = self.rt.registry.invoke(
            self.rt.ctx, "reminder.create", {"text": "call Sam", "at": "2026-12-06T17:00", "zone": "UTC"}
        )
        self.assertTrue(result.ok, result.message)
        self.assertTrue(result.data["verified"])

    def test_verification_false_when_row_missing(self) -> None:
        result = self.rt.registry.invoke(
            self.rt.ctx, "reminder.create", {"text": "x", "at": "2026-12-06T17:00", "zone": "UTC"}
        )
        self.rt.scheduler.cancel(result.data["id"])
        # Re-running the postcondition on a deleted row must report False.
        spec = self.rt.registry.get("reminder.create")
        self.assertFalse(spec.postcondition(self.rt.ctx, {}, result))


if __name__ == "__main__":
    unittest.main(verbosity=2)
