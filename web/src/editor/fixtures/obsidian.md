---
title: Release checklist
tags: [ops, release]
aliases:
  - Deploy day
---

# Release checklist

Links: [[Deploy guide]], [[Deploy guide#Rollback]], [[Deploy guide#^step-3]], [[Deploy guide|how to deploy]], [[ops:On-call rota]] and an embed ![[Diagram.png]].

> [!NOTE]
> Run the backup before you deploy.

> [!warning]- Before you deploy
> Never restore over a live database.
>
> Second paragraph with **bold** and a [[Deploy guide]] link.

> [!tip]+ Open by default
> Use the staging key.

> [!danger]
> A callout with a list and a nested callout:
>
> - one
> - two
>
> > [!bug]- Nested and folded
> > Inner text.

> [!custom-thing]
> Unknown types read as notes.

This is ==highlighted== text. %% a hidden comment %% It has math $E = mc^2$ inline.

%%
A multi-line
comment block
%%

$$
\int_0^1 x\,dx = \frac{1}{2}
$$

A paragraph with a block id. ^para-1

An inline footnote^[kept as written] and a normal one.[^1]

## Steps ^steps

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

[^1]: The footnote text with **bold**.
