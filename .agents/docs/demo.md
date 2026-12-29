# The demo video

The README's video is made, not filmed, so it can be made again whenever the UI changes. A tape (`demo/tapes/`) says what happens in Fiber; the director (`demo/director/`, Swift) plays it on the real app and records a take into `demo/takes/`; the studio (`demo/studio/`, Remotion) cuts takes into a video with a moving camera. The camera keys off markers the tape leaves, not off pixels, so after a UI change a new take and a new render are all it takes. `make demo` records `readme.tape` and renders it; `make demo TAPE=smoke` checks the whole pipeline in seconds.

## Recording a take

A take takes over the Mac while it records. The director brings Fiber to the front through AX and posts real input where the hardware's goes, so Fiber can't tell it from a person's: hover, key bindings and hold-to-quit behave as they do for one.

- Fiber must stay frontmost, since an inactive window dims its glass: a step that finds it in the background stops the take, and so does a person moving the mouse or pressing a key (the director's events carry a tag). A window manager that tiles or snaps windows fights the director over the frame. The terminal it runs from needs Accessibility and Screen Recording.
- Each take starts from a fresh profile. `Visit` pages load in a launch of their own, for history, which quits as the Dock's Quit does, since a SIGTERM exits without writing history. A `Search` engine is made the default in that launch over DevTools, on `chrome://settings/searchEngines`, because Chrome resets Secure Preferences written by hand. `Pin`s go into `Preferences`.
- The sites are served from `demo/sites` on localhost over HTTP and HTTPS, and `--host-resolver-rules` sends every host there, so a take never touches the network. The certificate is made per take and trusted by its public key (`--ignore-certificate-errors-spki-list`), as in Chrome's Web Page Replay; `.app` and `.dev` are HTTPS-only in Chrome, so tapes use `https://`.
- The recording is ScreenCaptureKit's, of the window alone at its pixel size: `take.mov` (HEVC, only changed frames, each at its host time), `window.png` (whose transparent corners the studio masks with) and `timeline.json` (markers, steps, keys and the pointer).
- The app is `out/Release`'s by default, DCHECKs off, as people get it.

## Tapes

Settings come first (`Window`, `Visit`, `Pin`, `Search`, `Open`, `Pointer`, `Cursor hidden`, `Seed`, `Fps`, `App`), then steps, one to a line (`Sleep`, `Type`, `Key`, `Hold`, `Move`, `Click`, `Scroll`, `Wait`, `Mark`, `Locate`, `Tree`). Steps before `Record` set the scene and aren't recorded; `#` starts a comment. `Mark` notes a time and a rect for the camera, so mark what animates in once it has settled.

A target is `window`; a point or rect in window points (`@X,Y`, `@X,Y,W,H`); an element of Fiber's UI by AX role and a label its title, description or value contains (`AXButton "Allow" #3` for the third); an element of the page by CSS selector (`page "#nearby"`, over DevTools); or one of `omnibar`, `palette`, `results`, `overlay` (its tabs) and `pins` (the first). To find a target, put `Tree` where it's needed and play the tape with `--rehearse`, which records nothing and writes the window's accessibility tree into the take. Searches of the tree skip pages' contents (`AXWebArea`).

## The studio

A cut is a Remotion composition in `demo/studio/src/cuts/`, listed in `cuts/index.ts`. `Take` frames the take's window by shots keyed to the take's markers or steps, tilted in 3D, with moves eased and fast ones motion-blurred in renders. `Keys` draws the take's shortcuts as keycaps kept on the window, never half on the backdrop. The README's cut loops, so it has no words and starts and ends on a `Backdrop` whose last frame leads into its first. `brand.ts` takes the icon from `core/branding/icon`.

GitHub plays a README video inline only from an upload, at most 10 MB on a free plan, and no animated AVIF or WebP. So Remotion renders near lossless and `encode.sh` encodes AV1 at the lowest CRF that fits (ffmpeg with SVT-AV1). Drop `out/readme.webm` into the README's editor on github.com and use the `user-attachments` URL it gives.

## The sites

Each folder of `demo/sites` is a host (`wayfarer.travel/lisbon/index.html` is `https://wayfarer.travel/lisbon/`). They're made up and work offline: no outside requests, only macOS's fonts, imagery in CSS and SVG, a `favicon.svg` each. Titles are short and distinct, as tabs show them, and pages keep clear of the window's top centre, where the omnibar opens. Text the palette should find has to be on its page and nowhere else in the tape's tabs. Pages that draw icons from an SVG sprite keep element IDs off its symbols' IDs, which `getElementById` would find first.

`readme.tape` tells one story, so each step has a reason: in Lisbon, Leo gets an email asking where he's staying so a friend can meet him for coffee nearby. He finds a café on Wayfarer's map, opens his mail pin to reply, finds the guesthouse's address with ⌘P, and pastes it into the reply. A change to a site or a step keeps it true.
