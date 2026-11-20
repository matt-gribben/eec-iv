# Retro theme evidence (UI polish spec §2.5, step S2e)

## References

`notes.md` and the PNGs here are the palette sources (copied from the research pass). The notes
also list `win98-progman-about.png`; that image carries an OS vendor logo and is left out of the
repository on purpose. Nothing in the theme is copied from it.

The token values are in `ui/src/theme.rs` (`RETRO`). Where they depart from the reference table:

- Status text is darker than the VGA set (`ok #005500`, `warn #6B3E00`, `error #990000`,
  `info #004C78`, `live #800080`), because the reference greens, reds and yellows fall below the
  4.5:1 text floor on the #C0C0C0 face. The VGA colours are kept for lamp fills (`ok_fill #00C000`,
  `warn_fill #FFFF00`, `error_fill #FF0000`, `info_fill #00FFFF`) with black lamp text.
- Muted text is #444444 and faint marks #666666; the reference #808080 is 2.2:1 on the face.
- Mono is Courier New (Lucida Console is not installed on macOS); UI text is Tahoma, then Verdana.
- Column headers are the raised face with bold black text (the dealer-tool screens in the notes);
  section headings are the navy gradient bar with white text.

## Layout

`bounds/01-main-paused-memory.txt` is the layout probe dump (`EEC_UI_BOUNDS`) of one Retro launch
with the A9L ROM at the default 1280x820 window, paused: one `name x y w h` line per panel, in
window points. The toolbar is one row (32) and the panels have their fixed sizes (CPU 371,
disassembly 548, peripherals 359, bottom 210). There is no Modern dump from the same build yet,
so the comparison of the two themes is still to be made.

## Screenshots

None yet. The click-driven harness (`../ui-shots/`) posts real input to the desktop and must only
run on a machine nobody is using; this step did not run it.
