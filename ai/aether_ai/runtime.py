"""Runtime assembly.

One place where the pieces are wired, with every dependency injectable so tests
run against a temporary store and a fake model instead of a real session.
"""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path

from .audit import AuditLog
from .broker import Broker
from .config import Paths
from .index import Indexer
from .inference import FakeInference, Inference, LlamaCppSocketInference
from .local_server import LocalServerInference
from .memory import Memory
from .model import ModelManager
from .planner import Planner
from .policy import PolicyEngine
from .scheduler import Scheduler
from .store import Store
from .tools import AppLauncher, Registry, ToolContext, default_registry


@dataclass
class Runtime:
    paths: Paths
    store: Store
    broker: Broker
    audit: AuditLog
    index: Indexer
    scheduler: Scheduler
    policy: PolicyEngine
    memory: Memory
    models: ModelManager
    inference: Inference
    apps: AppLauncher
    registry: Registry
    planner: Planner
    ctx: ToolContext
    degraded: bool = False

    @classmethod
    def build(
        cls,
        *,
        state_dir: str | Path | None = None,
        inference: Inference | None = None,
        dry_run_apps: bool = True,
        memory_enabled: bool = False,
        home: str | None = None,
    ) -> "Runtime":
        paths = Paths.default()
        if state_dir is not None:
            root = Path(state_dir)
            paths = Paths(state=root / "state.db", models=root / "models", manifest=root / "models" / "models.toml")
        paths.ensure()

        store = Store(paths.state)
        audit = AuditLog(store)
        broker = Broker(store, home=home)
        index = Indexer(store, broker, audit)
        scheduler = Scheduler(store, audit)
        policy = PolicyEngine()
        memory = Memory(store, broker, audit, enabled=memory_enabled)

        degraded = False
        if inference is None:
            socket_path = os.environ.get("AETHER_AI_SOCKET", "/run/aether-ai/llama.sock")
            server = os.environ.get("AETHER_AI_SERVER", "")
            if server:
                # Explicit loopback server, used on hosts without AF_UNIX.
                host, _, port = server.rpartition(":")
                inference = LocalServerInference(host=host or "127.0.0.1", port=int(port))
            elif os.path.exists(socket_path):
                inference = LlamaCppSocketInference(socket_path)
            else:
                inference = FakeInference(
                    script=[
                        "No local model is installed, so I cannot answer that. ",
                        "Install a model with `aether model install` and try again.",
                    ]
                )
                degraded = True

        models = ModelManager(paths.models, paths.manifest)
        apps = AppLauncher(dry_run=dry_run_apps)
        registry = default_registry()
        planner = Planner(registry, policy, audit)
        ctx = ToolContext(
            broker=broker,
            index=index,
            scheduler=scheduler,
            memory=memory,
            inference=inference,
            audit=audit,
            apps=apps,
        )
        audit.record("runtime.started", degraded=degraded, memory_enabled=memory.enabled)
        return cls(
            paths=paths,
            store=store,
            broker=broker,
            audit=audit,
            index=index,
            scheduler=scheduler,
            policy=policy,
            memory=memory,
            models=models,
            inference=inference,
            apps=apps,
            registry=registry,
            planner=planner,
            ctx=ctx,
            degraded=degraded,
        )

    def close(self) -> None:
        self.inference.unload()
        self.store.close()
