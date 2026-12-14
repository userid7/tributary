---
title: Release checklist
tags: [ops, release]
aliases:
  - Deploy day
---

# Release checklist

Links: [[Deploy guide]], [[Deploy guide#Rollback]], [[Deploy guide#^step-3]], [[Deploy guide|how to deploy]], [[ops:On-call rota]].

> [!NOTE]
> Run the backup before you deploy.

> [!warning]- Before you deploy
> Never restore over a live database.

> [!tip]+ Open by default
> Use the staging key.

> [!custom-thing]
> Unknown types read as notes.

This is ==highlighted== text. %% a hidden comment %% It has math $E = mc^2$ inline.

$$
\int_0^1 x\,dx = \frac{1}{2}
$$

A paragraph with a block id. ^para-1

An inline footnote^[kept as written] and a normal one.[^1]

## Steps

1. Tag the release
2. Build the binary

- [x] Changelog written
- [ ] Docs updated

```mermaid
flowchart LR
  A[Edit] --> B[Save]
```

```md
> \[!NOTE] and \[\[not a link]] stay inside code ==as is== ^x
```

[^1]: The footnote text.
