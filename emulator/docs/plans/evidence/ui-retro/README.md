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

## Screenshots and layout

`shots/` is the Retro set of every view in `../ui-after/`, from the same headless run
(`../ui-shots/shoot.sh`), so the machine state in each pair is identical. `shots/bounds/` holds the
probed panel bounds of each shot, and `shots/bounds-compare.txt` compares them with
`../ui-after/bounds/`: every shot has the same panel bounds in both themes at the same window
size (the run fails otherwise).
