# Image thumbnails in Flutter bubbles (closed)

ARCHIVED 2027-01-01 — closed by commit `feat(thumbnails): image attachment
thumbnails in Flutter bubbles` (see `git log`).

## What the item was

Backlog P2: "Image thumbnails in Flutter chat bubbles (TUI stays chip-only)."

## What shipped

- Rust owns the decision: `files::is_image_attachment` (MIME wins,
  `image/*` except SVG; extension fallback for raster formats), exposed
  as the sync FRB `api::attachment_is_image` and the web
  `attachmentIsImage` arm.
- The Flutter attachment chip resolves the blob location once for images
  and renders a decoded thumbnail above the canonical chip through a
  conditional-import widget (`Image.file` native, `Image.network` web);
  failures degrade to the plain chip. Non-images never resolve a path.
- Tests: Rust unit cases for the predicate; Flutter widget tests for
  thumbnail-vs-chip rendering.
