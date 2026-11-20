# Retro UI theme: reference evidence and derived palette

Collected 2026-11-20. This is research only. Product names appear here only to identify sources. The theme itself
must use the generic token names in the tables below. It must not use logos, product names or trademarks.

## 1. Files saved in this folder (all freely licensed)

| File | Source URL | Licence (per Commons) | What it shows |
|---|---|---|---|
| `win98-exit-msgbox.png` | https://commons.wikimedia.org/wiki/File:Windows_98_Exit_Windows_message_box.png | Public domain | A Win98 message box (246x106, lossless). It shows the active title gradient, the window frame bevel, the face colour, the default button with its black ring, and a second normal button. The face, bevel, title-gradient and button-edge hexes in this document were measured from this file. |
| `win98-progman-about.png` | https://commons.wikimedia.org/wiki/File:Windows_98_Program_Manager_about_box.png | Public domain | A Win98 about box. It shows etched separator lines, body text in the 8 pt system face, and the OK button. It contains an OS vendor logo and a placeholder licensee string ("user3412"). It is reference only, so copy nothing from it. |
| `win98-progman-fullscreen.png` | https://commons.wikimedia.org/wiki/File:Windows_98_full_screen_Program_Manager.png | Public domain | An 800x600 Win98 frame. It shows the title gradient across the full width, the menu bar (rows 18-37) and the #808080 app workspace. |
| `win2000-msgbox-7zip.png` | https://commons.wikimedia.org/wiki/File:Message_box_Windows_2000_DE,_7-ZIP_Archivtest,_VirtualBox.png | Public domain | A tiny Win2000 OK message box (122x100) with the title "Teste". It comes from the same VM series as the Paint prompt and has the same reduced-colour caveat: the histogram is only #D7D0C8, #000080, #000000, #FFFFFF and #808080, and the title is flat #000080 (rows 3-20, so the caption is 18 px). Use it for layout only. |
| `win2000-paint-save-prompt.png` | https://commons.wikimedia.org/wiki/File:VirtualBox_Windows_2000_DE_25_10_2023_20_53_05_crop.png | Public domain | A Win2000 Yes/No/Cancel prompt with a warning icon. Caveat: the VM ran at reduced colour depth. Its histogram is almost entirely the 16-colour VGA set, the face measures #D7D0C8 rather than #D4D0C8, the title is flat #000080 with no gradient, and the dark shadow is #000000. Use it for layout only, not for Win2000 hex values. |
| `wine52-winecfg-classic.png` | https://commons.wikimedia.org/wiki/File:Winecfg_in_32bit_mode_(v_5.2).png | LGPL | A Wine dialog drawn with the Win2000-style "Windows Standard" defaults. Only the client area is valid evidence, because the title bar comes from a Linux window manager. It shows the #D4D0C8 face, #0A246A selection, the sunken list edge (#808080 then #404040), the etched group box (#808080 then #FFFFFF), the default button ring and tabs. |

## 2. Sources viewed but not saved (copyright, or the page marks images do-not-copy)

The ford-trucks slides, the Tech2Win PDF and the SSP 295 PDF were viewed and measured from temporary scratch copies, which have since been deleted. The other rows are based on page text only; their images were not opened.

| Source URL | What it shows | Usable for |
|---|---|---|
| https://www.ford-trucks.com/how-tos/ford-f-150/ford-f-series-how-to-use-ford-integrated-diagnostic-system-561241 (slides Slide-1-420007/8/9.jpg) | Screens from Ford's dealer tool of about 2013, the successor to WDS, running on XP Luna chrome (JPEG). A full-width tab band (deep blue, about #054E95) holds the large tab icons. Below it is a section heading ("System Utilities") in bold dark text on the face colour (sampled #ECE9D8, which is the XP face), then two white list panes. The selected row is very dark navy (about #010251) with bold white text. A bottom strip holds icons. At bottom right are a large blue tick (confirm) and a red cross (cancel). Separate modal dialogs: the warning has a pale yellow fill (about #FDFD99) with a bold title; the "invalid" error has a saturated red fill (about #FA3435); confirmation dialogs use large flat rectangular buttons about 2.5x normal height, with bold sans labels. | Layout idiom (tab band at top, tick and cross at bottom right, large touch buttons) and approximate accent hexes. Colours were sampled from rescaled JPEGs, so allow about ±5 per channel. The #ECE9D8 face and #7A9BE3 title come from XP, not from the application. |
| https://fenderbender.com/running-a-shop/operations/article/33027450/inside-the-ids | Text description of the same tool. Module and PID status colours: **green** = responded or within limits; **yellow** = stored fault code; **grey** = no response, or optional equipment absent; **red** = stopped responding or limit exceeded (the PID row turns red, and a red triangle latches on the trace); **blue** = the normal trace line. A "#" marks a controllable PID. Datalogger display modes: histogram/trace, bar graph, digital meter, XY plot. Preselected PIDs are shown dark grey and the others light grey. | Status semantics and the gauge and trace colour roles |
| https://www.fenderbender.com/running-a-shop/operations/article/33022484/tackling-the-ford-ids-part-1 | States that the later tool is "a 'port' … from the old Windows 98-based Worldwide Diagnostic System (WDS)". The original "used a touch screen", so its buttons "seem rather oddly placed for mouse navigation". | Confirms the Win98 base chrome and the large touch-target idiom of the late-90s dealer tool |
| https://fordscorpio.co.uk/fds2000.htm and https://auto-diagnostics.info/ford_wds2000 | WDS2000: released 1996, a laptop plus docking station; the operator touches the screen to confirm each step, and a Datalogger option is available. Each page has one photo (`images/fds2000.jpg`, `images/wds2000.jpg`), which was not opened, so the UI is not shown in anything examined here. | Era and interaction model (step-confirm touch flow) |
| https://aviondemand.com/wp-content/uploads/2022/10/GM_Tech2Win_User_Guide.pdf (pp. 7-9, 16) | A PC emulator of GM's 1996 handheld tester. The emulated LCD is pure #0000FF with white, blocky, fixed-pitch text and a dithered splash screen. The configurator uses light-green (#DEFFDE) and slate-blue (#849AB5) chrome. Everything outside the LCD is Windows 7 chrome and is not period evidence. | An optional "terminal panel" style: a blue field with white monospace text |
| https://www.vaglinks.com/Docs/SSP/VWUSA.COM_SSP_295_VAS_5051_5052_5053.pdf (p. 24, fig. S295_023; 2004) | VW-group dealer tester screens, redrawn as illustrations. The list pane is pale cyan (#C9EAFC) and the status/title cell is bright blue (#0497DA) with white text. Grey flat function buttons ("Test Instruments", "Go to", "Print") run along the bottom, and a bevelled scroll bar sits on the right. The p. 25 status table lists OK / Cannot be accessed / Fault / Not coded. | An alternative list tint and the bottom function-key row idiom. The figures are illustrations, not true screenshots. |
| https://www.ross-tech.com/vag-com/tour-old/adv-meas-blocks.html | From the page text only; the images were not opened. Advanced measuring blocks for an aftermarket VW-group tool: select up to 12 values from 12 groups, with buttons [Acceleration], [Log], [VAG-Scope] and [Done, Go Back], and logs saved under `C:\Program Files\VAG-COM\Logs`. Image paths: `screens/606/adv-meas-blocks.png`, `adv-meas-blocks-select.png`, `acceleration.png`. The site header carries a "do-not-copy-this-picture" marker. | Button naming idiom only; nothing downloaded |
| https://peteroupc.github.io/classic-wallpaper/docs/uielements.html | Windows 95 "Windows Standard" defaults: ButtonFace 192,192,192; highlight 255,255,255; shadow 128,128,128; dark shadow 0,0,0; light 192,192,192. Light falls from the upper left. Pressed content shifts 1 px right and 1 px down. Disabled text is embossed (highlight colour, plus shadow colour offset by 1 px up and left). | Bevel rules and disabled-text emboss |
| https://raw.githubusercontent.com/wine-mirror/wine/wine-0.9.40/dlls/user32/sysparams.c (lines 86-116) | Wine's 2007 default colours, which match Win98: ActiveTitle 0 0 128, GradientActiveTitle 16 132 208, InactiveTitle 128 128 128, GradientInactiveTitle 181 181 181, InactiveTitleText 192 192 192, Hilight 0 0 128, InfoWindow 255 255 225, HotTrackingColor 0 0 255, AppWorkSpace 128 128 128, Background 0 128 128. | Values for the inactive title, tooltip and hot-track colours, which the screenshots don't show |
| https://raw.githubusercontent.com/wine-mirror/wine/master/dlls/win32u/sysparams.c (lines 5746-5857) | Current Wine defaults, which match Win2000 "Windows Standard": ButtonFace 212 208 200, ActiveTitle 10 36 106, GradientActiveTitle 166 202 240, InactiveTitle 128 128 128, GradientInactiveTitle 192 192 192, ButtonDkShadow 64 64 64, Hilight 10 36 106. Metrics: CaptionHeight -270 twips (18 px), ScrollWidth -240 (16 px), MenuHeight -270 (18 px), BorderWidth -15 (1 px). CaptionFont is bold. | The Win2000 variant column, and sizes |
| https://learn.microsoft.com/en-us/windows/win32/intl/using-ms-shell-dlg-and-ms-shell-dlg-2 | The Win98 shell font is MS Sans Serif. "MS Shell Dlg 2", introduced with Win2000, maps to Tahoma. | Fonts |

## 3. Measurement method

Hexes marked **[px]** were read pixel by pixel (ImageMagick `%[hex:p{x,y}]`) from the lossless PNGs above.
**[src]** means the value was taken from Wine source or Microsoft text.
**[jpg≈]** means it was sampled from JPEG or rescaled images, which gives about ±5 per channel.
**[derived]** means it was chosen to fit the role described by a source, but no source gives the hex.

Win98 traces (`win98-exit-msgbox.png`):

- **Window frame:**
  - Top-left: outer row/column #DFDFDF, inner #FFFFFF.
  - Bottom-right: outer #000000, inner #808080.
  - One row of face (#C0C0C0), then the caption.
- **Caption:** 18 px tall (y = 3..20). Gradient #000080 → #1084D0, left to right. The right end was confirmed by the dominant pixel #1084D0.
- **Normal button:**
  - Top-left: outer #FFFFFF, inner #DFDFDF.
  - Bottom-right: outer #000000, inner #808080.
- **Default button:** the normal button plus a 1 px #000000 ring outside it.

Win2000 traces (Wine client area):

- **Sunken list/field:** top-left outer #808080, inner #404040. Bottom-right outer #FFFFFF, inner #D4D0C8.
- **Group box:** etched as #808080 then #FFFFFF.

## 4. Derived palette (theme tokens, no product names)

Base = late-90s classic grey (Win98-equivalent; the best-evidenced set, and the one that matches the Win98-based dealer tool).
The variant column holds the warm-grey early-2000s set.

| Token | Base hex | Variant (2000-style) | Evidence |
|---|---|---|---|
| `face` (window/dialog/button face) | **#C0C0C0** | #D4D0C8 | [px] win98-exit-msgbox; [px] winecfg; Wine src |
| `bevel-hi` (outer light edge of raised controls; inner light edge of window frame) | **#FFFFFF** | #FFFFFF | [px] both |
| `bevel-light` (inner light edge of raised controls; outer light edge of window frame) | **#DFDFDF** | #D4D0C8 | [px] win98 (Wine 0.9.40 says 224 and the Win95 docs say 192; the pixel wins) |
| `bevel-shadow` (inner dark edge) | **#808080** | #808080 | [px] both |
| `bevel-dark` (outer dark edge, default-button ring) | **#000000** | #404040 (window/field), #000000 (default-button ring) | [px] win98; [px] winecfg; Wine src |
| `workspace` (empty MDI/app background) | **#808080** | #808080 | [px] win98-progman-fullscreen; Wine src |
| `title-start` (active caption, left) | **#000080** | #0A246A | [px] win98; Wine src (variant) |
| `title-end` (active caption, right; linear horizontal gradient) | **#1084D0** | #A6CAF0 | [px] win98; Wine src only (variant) |
| `title-text` | **#FFFFFF** bold | #FFFFFF bold | [px]; Wine src (bold caption font) |
| `title-inactive-start` / `-end` | **#808080 → #B5B5B5** | #808080 → #C0C0C0 | Wine 0.9.40 src / Wine master src |
| `title-inactive-text` | **#C0C0C0** | #D4D0C8 | Wine src |
| `section-bar` (in-window section heading strip) | **#000080 → #1084D0** gradient, white bold text | #0A246A → #A6CAF0 | [derived] design choice that reuses the caption gradient. What was observed in the dealer tool was a heading in bold dark text on `face` [jpg≈]. |
| `tab-band` (top strip of large icon tabs) | **#054E95** | same | [jpg≈] dealer-tool tab band |
| `list-bg` (lists, fields, data tables) | **#FFFFFF** | #FFFFFF | [px] winecfg; dealer tool white panes [jpg≈] |
| `list-bg-alt` (optional tinted list) | #C9EAFC | — | [jpg≈] VW SSP 295 illustration |
| `select-bg` | **#000080** | #0A246A | Wine 0.9.40 Hilight / [px] winecfg; dealer tool row ≈#010251 [jpg≈] |
| `select-text` | **#FFFFFF** (dealer-tool style uses bold) | #FFFFFF | [px]; [jpg≈] |
| `text` | **#000000** | #000000 | [px] |
| `text-disabled` | **#808080** with a 1 px #FFFFFF emboss offset down-right | same | Wine src GrayText; peteroupc emboss rule |
| `tooltip-bg` / `tooltip-text` | **#FFFFE1** / #000000 | same | Wine src InfoWindow |
| `link/hot` | **#0000FF** | #0000C8 | Wine 0.9.40 / master HotTrackingColor |
| `warn-bg` (warning dialog/panel fill) | **#FFFF99** | same | [jpg≈] dealer-tool warning dialog sampled #FDFD99/#FAF99E |
| `error-bg` (fault/invalid dialog fill) | **#FF3333** | same | [jpg≈] dealer-tool error dialog sampled #FA3435/#FF3334 |
| `ok` (status lamp fill and text: responded, in limits) | **#008000** | same | [derived] from the 16-colour VGA set; role from the Fender Bender text |
| `caution-fill` (stored fault) | **#FFFF00** | same | [derived] VGA; role from Fender Bender |
| `caution-text` (on a light background) | **#808000** | same | [derived] VGA |
| `fault-fill` (limit exceeded, lost comms) | **#FF0000** | same | [derived] VGA; role from Fender Bender |
| `fault-text` (on a light background) | **#800000** | same | [derived] VGA |
| `inactive-status` (no response, absent) | **#808080** | same | [derived]; role from Fender Bender ("grey") |
| `confirm-glyph` (tick) / `cancel-glyph` (cross) | **#0000FF** tick / **#FF0000** cross, on `face` buttons | same | [derived] hex; blue tick / red cross roles seen in dealer-tool slides |
| `terminal-bg` / `terminal-fg` (optional handheld-LCD panel) | **#0000FF** / **#FFFFFF** | same | [px of a lossless PDF image] Tech2Win emulated LCD |

### Gauge and graph bands

| Token | Hex | Evidence |
|---|---|---|
| `gauge-face` | #FFFFFF, inside a 2 px sunken bevel | [derived] list-bg + sunken-field rule |
| `gauge-band-ok` | #008000 | [derived] VGA; green = within limits (Fender Bender) |
| `gauge-band-caution` | #FFFF00 | [derived] VGA; yellow role |
| `gauge-band-caution-edge` | #808000, 1 px | [derived] VGA |
| `gauge-band-fault` | #FF0000 | [derived]; red = exceeded (Fender Bender) |
| `gauge-bar` | #000080 | [derived] from select-bg |
| `gauge-needle` | #000000 | [derived] |
| `graph-bg` / `graph-grid` | #FFFFFF / #C0C0C0 (1 px dotted) | [derived] |
| `graph-trace` | #0000FF, 1 px | Fender Bender: blue = normal trace |
| `graph-limit-marker` | #FF0000 triangle, latched | Fender Bender: red triangle stays latched |

## 5. Fonts and sizes

| Role | Font (period) | Web stack suggestion | Size |
|---|---|---|---|
| UI body, menus, buttons, lists | MS Sans Serif 8 pt (Win98) / Tahoma 8 pt (Win2000 "MS Shell Dlg 2") | `Tahoma, "MS Sans Serif", Verdana, "DejaVu Sans", sans-serif` | 11 px (8 pt at 96 dpi). The 8 pt size is [recalled]; the Microsoft page gives faces only. Pixel support: the "OK" label in win98-exit-msgbox spans glyph rows 3-13 of the button crop, which is consistent with an 11 px font. No letter-spacing; anti-aliasing off where possible. |
| Window caption / section bar | Same face, **bold** | same | 11 px bold [src: Wine bold CaptionFont]; text 3-4 px from the left inside the bar [derived] |
| Dealer-tool dialog titles | Bold sans (Arial-like), large | `Arial, Helvetica, sans-serif` | 14-16 px bold [jpg≈ IDS] |
| Large touch buttons | Bold sans | same | 12-13 px bold [derived] |
| Numeric values / PID readouts / terminal panel | Fixed pitch | `"Lucida Console", "Courier New", monospace` | 12-13 px; 16-18 px bold for the "terminal" style [derived; the blocky fixed-pitch LCD text was seen in Tech2Win] |

## 6. Metrics and control shapes

- **Corners:** square everywhere, with zero radius. There are no drop shadows, and the only gradient is in caption and section bars.
- **Light direction:** light comes from the top left.
  - Raised edges are drawn hi/light on the top-left and dark/shadow on the bottom-right.
  - Sunken edges are the inverse.
- **Raised button:** 2 px bevel ([px] win98-exit-msgbox; pressed-state rule from peteroupc).
  - Top-left: outer `bevel-hi`, inner `bevel-light`.
  - Bottom-right: outer `bevel-dark`, inner `bevel-shadow`.
  - Pressed: the bevel inverts and the label shifts 1 px right and 1 px down.
  - Default button: an extra 1 px #000000 ring.
  - Focus: a 1 px dotted rectangle inside the button, inset 4 px [recalled].
  - Size: 23 px tall for dialogs ([px], including the ring) and 75 px minimum width ([recalled] from the classic dialog guideline of 50x14 DLU). "Touch" buttons are 48-56 px tall and at least 2.5x the normal width [jpg≈].
- **Window frame:** 2 px bevel ([px] win98-exit-msgbox).
  - Top-left: outer `bevel-light`, inner `bevel-hi`.
  - Bottom-right: outer `bevel-dark`, inner `bevel-shadow`.
  - Then a 1 px `face` margin, then an 18 px caption.
- **Sunken field/list/gauge well:** 2 px ([px] winecfg list box).
  - Top-left: outer `bevel-shadow`, inner `bevel-dark`.
  - Bottom-right: outer `bevel-hi`, inner `bevel-light`.
- **Group box / separator:** etched 1 px `bevel-shadow` with 1 px `bevel-hi` below or right of it ([px] winecfg), and the label cut into the top edge.
- **Scroll bar:** 16 px [src: Wine ScrollWidth]. The arrow buttons are raised; the track uses a 50% dither of `face` and `bevel-hi` [recalled].
- **Menu bar:** 18-20 px ([src] Wine MenuHeight 18 px; [px] win98-progman-fullscreen rows 18-37).
- **Tabs:** raised, with the active tab 2 px taller and joined to the page [recalled; tabs visible in winecfg but not measured].
- **Status bar:** a strip of sunken 1 px (`bevel-shadow`/`bevel-hi`) cells along the bottom [recalled].
- **Layout idioms (dealer tool):**
  - A full-width tab band of large icon buttons at the top.
  - A section bar.
  - Two-pane lists.
  - A bottom strip of function buttons, with confirm (tick) and cancel (cross) square icon buttons at bottom right.
  - Warning and error dialogs that fill their whole client area with `warn-bg` or `error-bg`.
