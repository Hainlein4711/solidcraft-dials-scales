# Dials & Scales

Parametric front-panel graduation pattern and text generator for SolidCraft: rotary dial scales, fluted control knobs, linear ruler scales, and panel meter bezels.

![Dials & Scales overview](images/workshop-card.png)

## Commands

| Command | Purpose |
| --- | --- |
| **Rotary Dial Scale** | Circular graduation dial with configurable sweep angle, major/minor ticks, center bore, and raised label in a font of your choice |
| **Rotary Control Knob** | Fluted control knob with optional base skirt, pointer rib/notch, and shaft bore |
| **Linear Ruler Scale** | Parametric linear graduation bar with major/minor ticks, end mounting holes, and unit label in a font of your choice |
| **Panel Meter Bezel** | Rounded-corner front-panel meter bezel with viewing window, rear recess, and corner mounting holes |
| **Edit Last Dial** | Reopens the last Dials & Scales dialog pre-filled with your previous parameters |
| **Replace Last Dial** | Takes back the last part and reopens its dialog, so the changed part takes its place |

## Label font

**Rotary Dial Scale** and **Linear Ruler Scale** offer the fonts installed on your computer for the label. Leave **Font** empty for SolidCraft's standard font.

## Requirements

- SolidCraft 0.80.0 or newer


## Replace the last part

**Edit Last Dial** makes another part and leaves the first one in the design. **Replace Last Dial** takes the first one back and then opens the dialog with its values.

- It works only directly after the part was made. If you changed anything in the design since, or closed and reopened it, nothing is taken back and the command says so.
- The part is gone while the dialog is open. If you cancel, Redo in SolidCraft brings it back.

## Works well with

- [Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures)
- [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup)
- [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts)

## License

Dual-licensed under MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
