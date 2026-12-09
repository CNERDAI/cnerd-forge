# Project Brief

> The comprehensive current product requirements are maintained in [CNerd Forge — PRD](PRD.md). This brief preserves the original product thesis and early Alpha scope; its scheduler and provider statements are historical.

## Name

CNerd Forge (original repository/project name: CNERD Agent Center)

## Problem

Developer agent tools can consume excessive context, hide execution details, and couple users to a single workflow or provider. Developers need a clear workspace where Codex can operate on real projects while users can see and control context, commands, diffs, permissions, and task history.

## Positioning

An open-source agent workspace built around Codex and OpenAI first, optimized for efficient context usage and practical developer workflows.

Future model providers should be possible through adapters, but they are not the launch focus.

## Primary users

1. Developers using Codex for hands-on software development.
2. Technical founders and builders managing multiple projects.
3. Power users who want agent workflows without uncontrolled token/context use.
4. Later: non-developer users using task-oriented agents.

## Core differentiators

- ContextGuard: minimum-sufficient-context philosophy.
- Deterministic-first execution.
- Visible permissions and approvals.
- Usage/context telemetry.
- Project-centric rather than endless-chat-centric UX.
- Codex-first integration.
- Provider-neutral internal boundaries.
- Local-first desktop operation.

## Long-term conceptual layers

1. Desktop UI
2. Orchestrator/workflow runtime
3. ContextGuard
4. Execution/tool layer
5. Provider adapters
6. Local persistence
7. Scheduler
8. Optional cloud/team services

## Scheduling direction

CNERD Agent Center owns its scheduler/workflow engine.

ChatGPT scheduled tasks may be offered later as an optional integration for ChatGPT-native reminders/research/monitoring. They are not the execution foundation of local Codex workflows.

The local scheduler should eventually support:

- time triggers;
- event triggers;
- condition watches;
- task dependencies;
- approval gates;
- retries;
- run history;
- budgets.

Scheduler implementation is not part of Alpha 0.01.
