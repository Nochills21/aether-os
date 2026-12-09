"""Aether AI - private on-device assistant for AetherOS.

V1 scope: local chat, model manager, local history, permitted file search and
document Q&A, system information, app launching, persistent reminders,
exclusions and an activity log.

The model is never the security boundary. Every capability is enforced by
`aether_ai.broker.Broker` in trusted code, outside the model's reach.
"""

__version__ = "1.0.0"

V1_FEATURES = (
    "local-chat",
    "model-manager",
    "local-history",
    "file-search",
    "document-qa",
    "system-info",
    "app-launch",
    "reminders",
    "exclusions",
    "activity-log",
)

# Declared but deliberately absent in V1. Requesting one is an error, never a
# silent downgrade: a V1 build must not pretend to automate or listen.
V2_FEATURES = ("multi-step-tasks", "screen-control", "file-write-tools")
V3_FEATURES = ("memory", "voice", "skills", "workflows")


def feature_state(name: str) -> str:
    """Return IMPLEMENTED / PARTIAL / NOT IMPLEMENTED for a named feature."""
    partial = {"memory": "PARTIAL"}
    if name in V1_FEATURES:
        return "IMPLEMENTED"
    if name in partial:
        return partial[name]
    return "NOT IMPLEMENTED"
