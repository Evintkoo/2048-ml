# 03-Hyperparameter-Optimization — plan by plan execution

This index lists ordered tickets, their evidence, and remaining acceptance work.

## The plans

| Plan | Subject | Status |
|---|---|---|
| [01-hyperparameter-search](01-hyperparameter-search.md) | Hyperparameter Search | PARTIAL — two integer parameters wired for two model families with repeated synthetic smoke and opt-in fold-level pruning; research results on the canonical corpus pending |
| [02-search-space](02-search-space.md) | Search Space | COMPLETE — versioned two-parameter contract matches the root adapters |
| [03-pruning-strategy](03-pruning-strategy.md) | Pruning Strategy | PARTIAL — fold-level pruning implemented via a new AutoML reporting API (unpublished commit); real-corpus validation pending |

## Reading paths

1. Read tickets in repository-relative lexicographic order.
2. Check its status and evidence before implementing remaining work.
3. Update the root `PLAN-TICKET-LEDGER.md` after each ticket changes.

## Provenance

The Planout writing standard was applied after the ticket audit. Ticket bodies retain their original scope and detail; standardized metadata and acceptance sections make status and completion criteria explicit.
