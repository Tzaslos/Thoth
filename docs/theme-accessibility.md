# Theme accessibility

Theme colors resolve centrally so keyboard focus, text, status indicators, forms, dialogs, and charts update together. Six-digit HEX values are validated before use or persistence; arbitrary CSS is rejected by the Rust settings command. Accent foreground is selected from black or white according to contrast. Muted text is adjusted against its surface, and status distinctions keep dedicated success, warning, danger, and info colors.

The target for normal text is WCAG AA 4.5:1 and meaningful controls/graphical boundaries target 3:1. The Appearance panel reports low accent contrast and selects a readable foreground. Keyboard users retain visible `:focus-visible` outlines; controls have accessible names, and status is conveyed by text as well as color. Check custom palettes in the live preview, especially when selecting extreme surface colors.
