# Diagrams

A flowchart:

```mermaid
flowchart LR
  A[Draft] --> B{Reviewed?}
  B -->|Yes| C[Publish]
  B -->|No| A
```

A sequence diagram:

```mermaid
sequenceDiagram
  participant Editor
  participant Mermaid
  Editor->>Mermaid: render(source)
  Mermaid-->>Editor: SVG diagram
```

A state diagram:

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Rendering: type
  Rendering --> Ready: valid
  Rendering --> Error: syntax error
```
