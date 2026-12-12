# Veil landing redesign: design research brief

Captured 2026-12-13 at 1440x900. Shots: `~/veil/docs/site-research/shots/<site>-<n>.jpg` (1 = first viewport, 2-4 = scrolled ~820px each).
Sites captured: enform, linear, raycast, screenstudio, cleanshot, things, mymind, arc, te, nothing, proton, onepassword, veil.
Caveats: arc.net is currently a "farewell, shutting down 22 Dec 2026" page (not representative; Dia is the successor). nothing.tech was blocked by a region modal in the shot. 1password's shot is partly covered by a cookie banner. Font numbers below are computed from the live DOM where noted.

## 1. Read before the sites: what the owner's own docs say vs what is live

`~/Documents/hushbacks/docs/design-principles.md` describes an "editorial-meets-instrument" language: Fraunces serif headings with one italic muted emphasis word, mono 11px uppercase tracked eyebrows, Inter body, depth from alpha tints and light rather than boxes, one glow accent. That is the **app** (Settings) language. The **live marketing site** (enform-1..4) is different: see section 2. The v3 research file (`videos/hero-form-candidates/v3-research/RESEARCH.md`) is the best statement of the taste: "One huge headline, tight tracking... The headline is the design", "One light source, not a gradient wash", "Separate by fill and space, not borders", "Proof and specifics hook... Generic copy is what makes AI-looking forms look fake", "specific verb, sentence case". The b2tf SYNTHESIS says: neutral body + 1 accent (2 max), colour reserved for signal, value changes stepped not tweened, instrument readouts in inset wells, mono/tabular figures for numbers, engraved tracked caps for labels.

## 2. Enform (the owner's bar)

Shots: enform-1..4.
- **Headline:** "The survey tool / that reads the replies." Inter at weight 900, tracking about -0.04em, roughly 75-80px, two lines, near-black on a saturated sky-blue page. The headline is the whole hero; nothing competes.
- **Sub:** "Say what you want to ask. Enform writes the survey, sends one link, and counts what people said." CTA pair: "Try it out" (dark pill) + "See an example" (ghost). Under it: "Free, no card. Or count some sample replies".
- **Colour/world:** a full sky-blue gradient with halftone-dot clouds, floating tilted product cards on both sides of the headline (a survey card left with a clay-pumpkin mascot, a "22 of 47 people" quote card right, slightly rotated like a sticker). One world, one idea (sky), everything else is white glass and black. Not a serif, not cream.
- **Hero device:** the product is shown as real artifacts, not mockups-of-mockups: the second viewport is a gallery of real generated forms under "Every one of these started as one sentence." with mono eyebrows (`CANCEL SURVEY`) and the user's literal prompt as caption: "A cancel survey for my invoicing app". The prompt is the proof.
- **Scroll section:** sticky split layout. Left: numbered chapters in small mono-ish numerals ("01 Write / 02 Answer / 03 Read / 04 Time / 05 Present") with huge bold two-line headings ("Answering takes a minute.", "Every reply, read and counted.", "Hours by hand. Minutes here."). Right: one framed app window that changes per chapter, with named cursors ("Rhea . Freelancer", "Maya . Product") as the human touch. Inactive chapters fade to ~30% opacity. Chapter tabs at the bottom.
- **Density:** low. Roughly three things on screen at once. Product UI is shown at believable size with real numbers (22 / 14 / 13 / 9 of 47).
- **Copy voice (verbatim):** "Ask people. Hear what they said." / "Every one of these started as one sentence." / "Real forms Enform built. Pick one and start from its sentence, then make it yours." / "Answering takes a minute." / "One link, any screen. Every reply comes straight back to you." / "Hours by hand. Minutes here." / "The same 47 replies, read both ways." Short declaratives, concrete numbers, the user's own sentence as the example, no adjectives like "powerful/seamless". Rules from `COPY-REWRITE.md`: plain verbs ("what you want to ask", never "learn/insights/signal/patterns"), sentence case, no em-dash glue, no new facts.
- **What makes it feel designed:** one big committed colour idea, heavy tight type, product shown as real content, tiny human details (named cursors, a mascot, tilted cards), and copy that quotes real inputs.

## 3. Reference sites

### Linear (linear-1, linear-3)
- Hero H1 "Where your teams plan, build, and review software" is only 44px / weight 590 / -0.01em, left-aligned, in the lower half of a black panel with a lot of empty space above it. Restraint, not size.
- The product window is cropped by the fold and already mid-action (a typed prompt "Trip summary build this|"), so the hero is a live moment.
- Section 3 is a bordered 3-column grid on near-black with hairlines, each cell: a dim illustration + one bold lead word + grey sentence ("**Signals.** Understand what your customers actually want."). Lead-word-then-sentence is a very reusable copy pattern.
- Colour: black, greys, one teal/colour per icon. Buttons are pale pills.

### Raycast (raycast-1, raycast-2)
- Hero is one huge art object: red diagonal light beams with grain on #07080A. Headline "Your shortcut to everything." 64px / 600 / -0.02em, centred over it. Sub is a flat 2 lines, then a single "Download for Mac" pill and a mono footnote: "macOS Tahoe and Apple Silicon required / Install via Homebrew | Download V1".
- The Mac-utility trick: the footnote is mono, tiny and grey, so requirements read like a spec line, not a disclaimer. Also offers Homebrew, which signals dev audience.
- Scrolled: a pure black void, then "Take shortcuts, not detours. / One interface, everything you need." (white line, grey line), then the product inside a faithful macOS menu-bar frame (Finder, File, Edit... clock "Mon Jun 22 9:41 AM"). The fake menu bar is the context device. Veil lives in the menu bar, so this is directly relevant.

### Screen Studio (screenstudio-1, screenstudio-3)
- H1 "Beautiful screen recordings, in minutes." 72px / 600 on pure black, in one line spanning almost the full width; sub with the key nouns brighter ("**zooms, motion, sound, and framing.** Every demo and tutorial comes out polished.").
- App icon glow + one pill badge above, one purple (#4F3CF5-ish) CTA with a requirements line under it ("macOS 13.1 or later recommended").
- The product is shown as the real editor UI: timeline with a yellow clip bar and purple zoom bar, wallpaper picker, webcam bubble. Dense but legible and truthful. Then a logo strip ("Used by people at").

### CleanShot X (cleanshot-1, cleanshot-3)
- Light page, soft blue wash. H1 is a joke with a turn: "There are average capture apps. And there's CleanShot." 60px / 600 / -2%, with "apps." in blue. Sub: "The Mac-native toolkit for screenshots, recordings and collaboration. Trusted by 250,000+ users."
- Feature section: pastel gradient cards (peach, blue, periwinkle), each a tiny live demo (webcam bubble, "Continue with email" click highlight, a ⌘F keycap). Card titles are verb phrases: "Add your camera", "Highlight every click", "Show keystrokes". Very scannable.
- Weakness to avoid: generic testimonial card and stock-looking structure; confident but not distinctive.

### Things (things-1, things-3)
- Almost nothing: a huge 3D app icon, the word "Things", four lines of grey sans centred, "Watch Introduction Video", an App Store Awards laurel. Pale blue-grey (#F0F4F8) page.
- Scrolled, it shows the real app on Mac, iPhone, iPad and Watch, true to the pixel. Proves that a calm page with one great object beats decoration.
- Copy is flat and factual: "Things is the award-winning personal task manager that helps you plan your day, manage your projects, and make real progress toward your goals." Competent, a bit corporate; the design carries it.

### mymind (mymind-1, mymind-3)
- The most distinctive typography of the set: H1 "Remember everything. Organize nothing." at 140px, weight 400, tracking -6%, in a high-contrast display serif, over a huge white disc against an orange/pink gradient aura. The disc is the stage.
- Sub uses inline coloured pill-outlined words ("notes", "bookmarks", "inspiration", "articles", "images") in five different hues, a charming small system.
- Copy is a pair of opposites in 2 sentences, then a long serif manifesto ("OUR MANIFESTO", drop cap "In", 34px serif, ~700px measure). Privacy is expressed as belief, not features. This is the strongest example of privacy tone without fear or shield icons.
- Orange/cream/black palette; the same cream-serif family Veil uses, but done with scale and conviction.

### Teenage Engineering (te-1, te-3)
- A black header with thin line icons and lowercase two-tier nav ("products / instruments, audio, designs"), then a wall of embossed white clay tiles (an advent calendar). Monochrome, tactile, product as sculpture. Nav text is 24px thin; Japanese microtext as texture.
- Lesson: tactile objects rendered in one material, one light. Applies to Veil's keycap (⌃⌥R) and blur-as-material, not to its layout.

### Nothing (nothing-1)
- Dot-matrix type for nav and labels in caps, a serif for the actual sentences ("Are you in the right place?", "Want Ear (note) first?"), yellow CTA slab, faint dot grid on charcoal. Mixed dot-matrix + serif is memorable. Partly hidden by a modal, so treat as impression only.

### Proton (proton-1)
- Privacy done in the conventional way: purple on white with soft aurora blobs, "A better internet starts with privacy and freedom", app icon grid, then trust badges (CNET, PC Mag, "Trusted by over 100 million"). Clean but interchangeable with every security brand. Useful as a counter-example of the privacy-tool look.

### 1Password (onepassword-1)
- Dark navy with a gold announcement bar, H1 "Secure access for every human and AI agent" at ~64px weight 400, pill CTAs, enterprise admin-console screenshot. Corporate. Counter-example; shows what "security product" defaults look like.

### Arc (arc-1)
- Currently a shutdown page: a black field of handwritten signatures, serif H1 "A farewell to Arc", scalloped edge, a "Timeline" in big serif. Notable for one thing: human marks (signatures) as the entire texture. Not usable as a product-site reference today.

## 4. Current Veil page (veil-1..4)

Computed: H1 is Gloock (a high-contrast display serif) at 92px, body Hanken Grotesk, bg #F2EEE5 cream, ink #15130F, accent #F0431B red-orange, mono for labels.

What reads as AI-generated, specifically:
1. **The palette and type are the default "AI editorial" recipe.** Cream paper + Gloock/Didone-ish serif H1 + one red-orange accent + mono uppercase eyebrow with a leading dash ("-- ON-DEVICE SCREEN-SHARE REDACTION FOR MAC") + noise texture. This exact kit appears on thousands of generated landing pages. It signals "tasteful" without a point of view. mymind uses a similar serif but earns it with 140px scale and a manifesto; Veil uses it as decoration.
2. **Everything is the same size of idea.** Hero, 3 cards, 3 numbered steps, edit-mode demo, 3 safety states, stat row, 2-col list, FAQ, footer CTA. Every section is "H2 serif, grey paragraph, rounded bordered cards". There is no moment that is loud, no moment that is quiet. Rhythm is flat.
3. **The cards section (veil-2) is generic and partly empty.** Three equal rounded cards with a title, grey paragraph and an outlined "See their view" pill. The third card ("The notification") shows a blurred orange-blue gradient and a half-visible clipped icon, so it reads as a placeholder. The second card uses the "TICKET #4471" red mono label gimmick. Cards-in-a-grid is the default AI layout.
4. **The 1 / 2 / 3 steps (veil-3)** use giant red serif numerals above bold titles above grey text above a mini-illustration: a textbook template. The third illustration is a dark box with "Your screen / Read on your Mac / Viewers" boxes joined by tiny red arrows, which is a diagram drawn because "AI pages have diagrams", not because it clarifies anything.
5. **The hero device is good but under-staged.** The drag-to-compare slider on a fake Slack ("Acme #demo-prep", Meera/Kabir/Ana) is the right idea and the best element on the page. Problems: it is a faux-Slack with invented names, the window chrome is a generic Mac frame, the blur is a coarse pixel mosaic (reads as cheap pixelate, not blur), the label pill "What they see | checked . 155 ms" is a nice touch but tiny, and the product's real surfaces (menu bar item, display picker, Zoom share dialog) are relegated to small boxes below the fold.
6. **Stats block.** "138/138 private details caught", "0 lines blurred by mistake", "~3 /s", "0 network calls" in a row of big numerals is a stock proof pattern. The numbers are real but they are generated-test numbers; the page itself admits "The test screens are generated with planted details". Big-number rows make weak evidence look strong.

Copy that reads AI-written:
- "Your screen, minus the card number." Cute-structured headline ("X, minus Y"), fine once, but the rest of the page copies this pattern of tidy aphorisms.
- "Every screen share is one wrong tab away." A stock fear-hook cadence.
- "Set it up once. Then share the way you already do." Two-beat reassurance sentence, again formulaic.
- "Fix a miss mid-meeting without anyone seeing you do it." Hyphen glue and "miss" is jargon.
- "When Veil isn't sure, viewers get blur." Good in content but part of the same epigram habit: nearly every H2 is a clipped two-clause line.
- Card titles "The config file / The support dashboard / The notification" are labels, not copy; descriptions then restate in generic verbs ("Banners that slide in mid-meeting get checked like everything else").
- Sub-hero is one 3-line sentence that lists nouns ("emails, phone numbers, card numbers and API keys") and says "Veil adds a second display to your Mac. It mirrors your screen live" before the visitor knows why they care. Too much mechanism before the moment.
- Section headings always pair with a paragraph that echoes them. Several paragraphs say the same thing twice (the hero sub, the step 3 text, the FAQ "Does anything leave my Mac?" and the "0 network calls" stat all state on-device in near-identical words).
- Missing: anything with a human voice, an opinion, a specific moment ("the .env you forgot was open"), or a real person's name/quote.

What is genuinely good and worth keeping: the drag-compare hero concept, the real menu bar dropdown, the Zoom share picker, the honest "What it doesn't" list, the "Veil - Redacted" display name, the plain FAQ.

## 5. Two directions

### Concept A: "Share-menu" (Enform-adjacent, product-as-stage, light)
One saturated world, like Enform's sky. Veil's world is the **meeting**: a slightly desaturated Zoom/Meet-blue-grey field (or a clean off-white with one soft blue-violet glow) with a real macOS menu bar across the top of the viewport, Veil's icon in it, and a Raycast-style faithful frame around the product.
- **Type:** Inter (or Inter Display) 800-900, -0.04em tracking, 80-96px hero, two lines, left or centred. Mono (JetBrains Mono / Geist Mono) only for ⌃⌥R, "Veil - Redacted", requirements. No serif.
- **Colour:** near-white or pale cool grey, ink black, ONE accent used only for the redaction state (the blur and the "Veil - Redacted" label), not decoration. Blur rendered as a true gaussian/frosted blur, not a mosaic.
- **Hero device:** a full-width faithful Mac desktop crop: menu bar with Veil icon, a Zoom/Meet-style share picker listing "Built-in Display" and "Veil - Redacted" (the exact thing users will click), and the Slack/terminal window behind it. A 1-second loop: open dropdown, pick display, the viewer thumbnail shows the blurred card number. Drag-to-compare stays as the second interaction.
- **Sections (5):** hero / "Real moments" gallery of 4 real screens each with caption in the user's voice (steal Enform's "Every one of these started as one sentence" = "Every one of these was open on a screen share", with a mono eyebrow like `.ENV FILE`) / one sticky split chapter section (steal Enform's sticky left chapters + framed right window, Write/Answer/Read = Install/Share/Edit) / limits and proof as one short honest panel / download.
- **Steal:** Enform's sticky chapters and caption-is-the-input device; Raycast's fake menu bar and mono requirements footnote; CleanShot's verb-phrase card titles; Linear's "**Lead word.** Sentence." pattern.

### Concept B: "Instrument" (dark, tactile, b2tf-style, privacy as hardware)
Treat Veil as a hardware-feeling instrument in a quiet dark room. Content is the meeting seen from your side; the product is a panel with a keycap and a "channel" readout.
- **Type:** a grotesk with character (Geist, Söhne-like, or Space Grotesk for labels) 72-110px weight 500 for the headline; tabular mono for all numerals and labels (tracked uppercase 10-11px, b2tf rule); no serif at all, or one italic serif word at most (Enform principle: emphasis by softening, not bold).
- **Colour:** #0B0B0C chassis, #1A1A1C panels, warm paper-grey text, one amber or signal-red lamp that only lights when redaction is active (b2tf: "colour stays off until the moment that matters"). The blur is the only soft thing on the page.
- **Hero device:** an inset display well showing the share. Left bezel "YOU" (sharp), right bezel "THEM" (blurred), a physical ⌃⌥R keycap with 2-3px press travel (80ms in, 120ms out, no bounce) that toggles edit mode on the well; counters in tabular mono that snap (checks/s, hidden count) rather than tween. Use the Raycast menu-bar frame to anchor it to the Mac.
- **Sections (5):** hero well / "What it hides" as an instrument legend (EMAIL / CARD / PHONE / KEY / TOKEN as lit channels) / how to share (3 real screenshots, no diagram) / "What it doesn't" limits as spec sheet / download with spec line "22 MB . macOS 14+ . Apple silicon".
- **Steal:** Teenage Engineering and b2tf material (single light, embossed tiles), Nothing's mono/serif mix, Raycast's single art object, Linear's hairline grids.

### Pick: Concept A
- It matches the owner's real taste signal (the live Enform site: one huge bold headline, product shown honestly at believable size, a human caption device), not the generic dark-instrument look which is its own cliche and clashes with the app's own plain menu-bar UI.
- It fixes Veil's biggest content problem: the strongest asset is the *moment of sharing* (the picker, the menu bar), and A makes that the hero instead of a faux Slack.
- It is cheaper to build and keep truthful: real UI captures plus one live blur demo. B depends on tactile CSS/3D polish and an invented hardware metaphor for a software utility.
- It lets us drop the cream/serif/red kit that is the main "AI slop" tell, replacing it with committed scale, one colour idea and specific copy.
- Borrow one thing from B: tabular mono for numbers and the "colour is signal" rule (accent appears only on redacted content).

## 6. Copy direction (for either concept)

Voice target: Enform. Short declaratives, concrete nouns, real numbers, sentence case, a person's actual sentence as example, no "seamless/powerful/effortless", no "X, minus Y" repeated, no "Set it up once. Then..." reassurance cadence, no em-dash glue.
Candidate headline lines to test (pick one, do not stack them): "Share your screen. Not your card number." / "The screen you share, with the secrets blurred." / "Screen share without the .env."
Candidate sub: "Veil adds a second display to your Mac. Share that one in Zoom, Meet or Teams. Emails, phone numbers, card numbers and API keys are blurred. You keep working on the real screen."
Support with: gallery captions as real moments (a .env, a support ticket, a payslip notification, a Slack DM); a plain limits line near the CTA ("Reads text only. Not faces or ads."); spec line in mono under the button. Drop the big-number stat row or reduce it to one honest sentence about the 26 generated test screens.

## 7. Best shots to view first
- `~/veil/docs/site-research/shots/enform-1.jpg`, `enform-3.jpg`, `enform-4.jpg`
- `~/veil/docs/site-research/shots/raycast-1.jpg`, `raycast-2.jpg`
- `~/veil/docs/site-research/shots/mymind-1.jpg`
- `~/veil/docs/site-research/shots/screenstudio-1.jpg`
- `~/veil/docs/site-research/shots/linear-3.jpg`
- `~/veil/docs/site-research/shots/veil-1.jpg`, `veil-2.jpg`, `veil-3.jpg` (current page)
