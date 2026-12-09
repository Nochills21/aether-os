"""Risk classification and approvals.

The model may propose an action. It may never approve one. Approval tokens are
created only by `PolicyEngine.approve_as_user`, which the CLI calls after showing
a preview; a token carries a single-use hash of the exact arguments approved, so
an approved "reminder at 17:00" cannot become "rm -rf /".
"""

from __future__ import annotations

import hashlib
import json
import time
import uuid
from dataclasses import dataclass
from enum import Enum
from typing import Any


class Risk(str, Enum):
    READ_ONLY = "read_only"
    LOW_RISK = "low_risk"
    CONSEQUENTIAL = "consequential"
    DESTRUCTIVE = "destructive"


@dataclass(frozen=True)
class Approval:
    token: str
    tool: str
    args_hash: str
    created: float
    from_user: bool = True
    used: bool = False


class ApprovalError(Exception):
    pass


def args_hash(tool: str, args: dict[str, Any]) -> str:
    payload = json.dumps({"tool": tool, "args": args}, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()[:32]


class PolicyEngine:
    """Classifies tools, issues approvals, and refuses self-approval."""

    def __init__(self, clock=time.time, ttl_s: int = 600) -> None:
        self.clock = clock
        self.ttl_s = ttl_s
        self._approvals: dict[str, Approval] = {}

    # -- classification ---------------------------------------------------
    def requires_approval(self, risk: Risk) -> bool:
        return risk in (Risk.CONSEQUENTIAL, Risk.DESTRUCTIVE)

    def allows_autonomy(self, risk: Risk) -> bool:
        """Destructive actions may never run on an autonomous plan."""
        return risk != Risk.DESTRUCTIVE

    # -- approvals --------------------------------------------------------
    def approve_as_user(self, tool: str, args: dict[str, Any]) -> str:
        token = f"a-{uuid.uuid4().hex}"
        self._approvals[token] = Approval(
            token=token,
            tool=tool,
            args_hash=args_hash(tool, args),
            created=self.clock(),
            from_user=True,
        )
        return token

    def consume(self, token: str, tool: str, args: dict[str, Any]) -> None:
        approval = self._approvals.get(token)
        if approval is None:
            raise ApprovalError("approval token is not valid")
        if approval.used:
            raise ApprovalError("approval token already used")
        if not approval.from_user:
            raise ApprovalError("approval must come from the user")
        if self.clock() - approval.created > self.ttl_s:
            raise ApprovalError("approval expired")
        if approval.tool != tool:
            raise ApprovalError("approval was for a different tool")
        if approval.args_hash != args_hash(tool, args):
            raise ApprovalError("approved arguments do not match the action")
        self._approvals[token] = Approval(
            token=approval.token,
            tool=approval.tool,
            args_hash=approval.args_hash,
            created=approval.created,
            from_user=True,
            used=True,
        )

    def reject_model_approval(self, candidate: Any) -> None:
        """Anything that did not come from approve_as_user is refused."""
        if isinstance(candidate, str) and candidate in self._approvals:
            if not self._approvals[candidate].from_user:
                raise ApprovalError("model-supplied approval rejected")
            return
        if candidate is None:
            return
        if isinstance(candidate, dict):
            raise ApprovalError("model-supplied approval rejected")
        raise ApprovalError("unrecognised approval")

    def pending(self) -> list[Approval]:
        return [a for a in self._approvals.values() if not a.used]
