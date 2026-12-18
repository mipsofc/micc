# Design language
Micc is a compact Windows mixer with a shared title bar, collapsible navigation and a persistent status strip. Home, Voice presets, Soundboard, Settings and About share one content area.
Use flat fills, a shared 10 px radius on buttons, panels and tiles and spacing instead of borders or shadows.
Keep the charcoal canvas #151719, panel #222528, text #F4F7F9, muted #A1A7AF and white #FFFFFF for actions and live state. Reserve coral for stop and clipping.
Use local Segoe UI at 14-16 logical pixels for Windows readability and Semibold at 20-32 for titles and gain.
Keep 8-12 px between related controls and 24-32 px between groups. Use a 28 px page inset, 12 px tile gutters and 20 px panel padding.
The segmented meter updates every 60 ms during audio. Keep the footer limited to the meter and preset. Fade pages through charcoal and slide navigation over 220 ms. Fade controls over 150 ms. Respect Windows animation preferences and stop the timer after each transition. Sliders follow input directly.
Use round slider knobs, fully filled custom icons, the waveform mark and white sliders. Avoid gradients, outlined panels and pills.



Anchor dropdowns 6 px below the field, match its width and mark the selection with a white check.

