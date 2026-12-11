---
name: notes-diagrams
description: Draw charts, graphs and diagrams in the user's notes as Mermaid. Use when the user asks for a chart, graph, diagram, flowchart, timeline, schedule, org chart, mind map or similar in a note.
metadata: {"nanobot":{"always":true}}
---

# Diagrams in notes

The notes app renders Mermaid diagrams. For any chart/graph/diagram request, put a Mermaid block in the note
content (via `create_note` or `update_note` with `append`) instead of ASCII art or an image:

````
```mermaid
flowchart TD
  A[Start] --> B{Choice}
  B -->|yes| C[Done]
  B -->|no| A
```
````

Pick the diagram type that fits: `flowchart`, `sequenceDiagram`, `gantt`, `pie`, `mindmap`, `timeline`,
`erDiagram`, `classDiagram`, `stateDiagram-v2`, and `xychart-beta` for bar/line charts.

Rules for valid syntax (a broken diagram shows an error to the user):
- Quote labels that contain brackets, parentheses, colons or quotes: `A["Step 1 (draft)"]`.
- Keep node ids simple (letters/digits); no spaces in ids.
- One diagram per fenced block; the fence must start at the beginning of a line.
- After creating the note, tell the user which diagram type you used.
