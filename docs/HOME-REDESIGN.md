# Home Redesign — DoL8

Repo: https://github.com/uyg7x/8DoTs
Site: https://uyg7x.github.io/8DoTs/
Hosting: GitHub Pages (static, no build step)
Stack: Plain HTML5 + CSS3 + vanilla JS only. No React/Vue/Angular/jQuery.
Version source of truth: pyproject.toml
Cache-busting: content-hashed filenames (do NOT create _headers)

## Vision
Home becomes a professional product landing page with:
1. Stacked "DoL8" logo in the header (DoL on top line, 8 on bottom line)
2. Split hero: left = headline + subhead + CTA; right = slideshow of the
   three engine demo outputs (from Step 2b — reuse, do not rebuild)
3. "Why we built this" section
4. "How it helps developers" section
5. "How it helps businesses" section
6. "Get started" CTA section at the bottom

## Task 1 — Header: stacked logo
- [ ] Replace the current single-line "DoL8" text with a stacked logo:
      "DoL" on top line, "8" on bottom line, stacked tightly
- [ ] Keep it as text (no image), baseline-aligned left
- [ ] DoL bold, 8 in accent color, sizes tuned so "8" reads as a suffix
- [ ] Preserve the existing nav order:
      Home · Feature · Docs · Blog · Install · GitHub
- [ ] Header stays sticky, no layout shift on scroll
- [ ] Works in light and dark mode if theme toggle exists

## Task 2 — Hero: split layout with slideshow
- [ ] Split into a 2-column grid: left 55% / right 45% on desktop
- [ ] Left column: eyebrow label + H1 + one-sentence subhead + two CTAs
      (primary "Get started" → Install, secondary "See features" → Feature)
- [ ] Right column: reuse the 3-slide carousel from Step 2b
      (Folder Comparison · Advisory · Linux Profiler) with the SAME
      verified demo outputs — do NOT invent new ones
- [ ] Keep the ASCII terminal hero visual above the H1 (per earlier rule)
- [ ] Mobile: stack to single column, carousel below the copy
- [ ] No code block in the hero copy — the terminal lives inside the carousel

## Task 3 — "Why we built this"
- [ ] Short section (1 heading + 2 short paragraphs)
- [ ] Content: time-based profiling hides energy cost; energy is what
      affects battery, cost, and carbon; existing tools estimate — 8DoTs
      measures RAPL directly
- [ ] Verify claims against README + dol8/rapl.py before writing
- [ ] If a claim cannot be verified, mark UNVERIFIED in Progress Log
- [ ] No bullets, no code — this is a short narrative section

## Task 4 — "How it helps developers"
- [ ] Section heading + 4 short cards (icon optional, inline SVG only)
- [ ] Card ideas (verify each in source before writing):
      - Catch energy regressions in CI (see .github/workflows + dol8/gate.py)
      - Compare two versions of a repo in one command (dol8/compare.py)
      - Audit a web page's energy before shipping (web profiler)
      - Understand which code paths cost the most (dol8 run + report)
- [ ] Each card: title + 1 sentence + "Learn more →" link to Feature

## Task 5 — "How it helps businesses"
- [ ] Section heading + 4 short cards, same style as Task 4
- [ ] Card ideas (verify or mark UNVERIFIED):
      - Lower cloud bills (kWh estimate per run)
      - CO₂ reporting (SCI-aligned grid factor)
      - Sustainable software credentials for RFPs
      - Compliance-ready reports (TXT, Markdown, PDF exports)
- [ ] Do NOT invent numbers. If the repo does not state a figure,
      write only what the code actually outputs.

## Task 6 — "Get started" CTA
- [ ] Section with a heading, one-line pitch, and 2 buttons:
      Primary: "Install 8DoTs" → Install
      Secondary: "Read the docs" → Docs
- [ ] Optional third link: "View on GitHub →"
- [ ] Section must not repeat content already in the hero

## Task 7 — Professional polish
- [ ] Typography: 2 font weights max (400 + 700), no more than 3 size steps per section
- [ ] Spacing: 8px scale only (8/16/24/32/48/64)
- [ ] Section padding: 64px top and bottom on desktop, 40px on mobile
- [ ] Color: one accent, one ink, two neutrals, one muted background.
      Contrast ratio ≥ 4.5:1 for all body text
- [ ] Subtle hover states on cards (translateY(-2px) + shadow), no bounce
- [ ] Consistent border-radius (pick one value, e.g. 8px or 12px, use everywhere)
- [ ] Remove any leftover old Home sections (video, capabilities grid, FAQ,
      quickstart panel, "Why it matters" duplicate) — they were relocated
- [ ] Run Lighthouse locally — Performance ≥ 95, A11y ≥ 95, Best Practices ≥ 95, SEO ≥ 95
- [ ] Page must still work with JavaScript disabled (stack slides, hide controls)

## Global rules (apply to all tasks)
- No new frameworks or libraries.
- No jQuery, no GSAP, no Swiper, no Bootstrap.
- Hero visual (ASCII terminal above H1) is EXEMPT from the "no code blocks" rule.
- Only document features verifiable in the repo. If in doubt, write UNVERIFIED.
- Read version from pyproject.toml — never hardcode.
- Use content-hashed filenames for CSS/JS. Do NOT create _headers.
- Commit after each task with a clear message (e.g. "home: split hero + carousel").
- Update Progress Log after every task.

## Progress Log

| Task | Status | Evidence (file:line or commit) | UNVERIFIED |
|------|--------|--------------------------------|------------|
| 1 Header logo | ⬜ | | |
| 2 Hero split | ⬜ | | |
| 3 Why we built this | ⬜ | | |
| 4 How it helps developers | ⬜ | | |
| 5 How it helps businesses | ⬜ | | |
| 6 Get started CTA | ⬜ | | |
| 7 Polish | ⬜ | | |