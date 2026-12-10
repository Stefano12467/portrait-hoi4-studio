# Portrait HOI4 Studio (Open Source)

## [⬇ DOWNLOAD FOR WINDOWS — Portrait_HOI4_Studio.zip](https://github.com/Stefano12467/portrait-hoi4-studio/releases/latest/download/Portrait_HOI4_Studio.zip)

> **Quick Start:** Download the `.zip` above, extract it, and double-click **`Portrait_HOI4_Studio.exe`** (portable, no installation required).  
> Browse all versions: [Releases](https://github.com/Stefano12467/portrait-hoi4-studio/releases/latest)

Native 64-bit Windows desktop application (**Rust**) + **MCP Server** for creating **Hearts of Iron IV** portraits and **zero-halo transparent PNG cutouts**, built for the HOI4 modding and Steam Workshop community. Ships in **English by default** with 9 languages supported (`EN`, `ES`, `PT`, `DE`, `FR`, `IT`, `ZH`, `RU`, `JA`).

## Key Features

- **HOI4 Studio**: Exact official portrait presets (`156×210` Leader/General/Operative/Scientist, `65×67` Advisor/Idea, `42×46` Air Ace), B&W historical colorizer, artist brushes (`Paint Color`, `Copy Color`, `Dodge`, `Burn`, `Smudge`), full RGB/HSV color picker with editable `#HEX`, and direct export to `.dds` (BGRA8), `.tga`, `.png`, and `.gfx`.
- **PNG Studio (Background Removal)**: Dedicated transparent-checkerboard workspace with Magic Wand v2 (`Shift+Click` add, `Alt+Click` subtract, `+1px`/`-1px`, `Delete`), Erase/Restore brush, **Edge Choke (0–4 px)**, **Anti-Halo RGB Decontamination**, **Auto-Trim**, original-resolution 32-bit PNG export, and optional local `rembg` integration.
- **HOI4 Generative AI (`4. Style`)**:
  - **Gemini Image API**: Enforces strict `3:4` framing and attaches the official HOI4 hazy gradient backdrop (`#E4E3D6 → #9A9B8E → #575B60`) as a second reference image to prevent aspect-ratio errors and wasted API credits.
  - **Local Stable Diffusion (Forge / Automatic1111)**: 100% free and private on your GPU (`http://127.0.0.1:7860`, launch with `--api`), with the official Negative Prompt built in.
  - **Copy Prompt**: Copies the full Prompt + Negative Prompt in 1 click for use in any external image generator.
- **MCP Server (`portrait-hoi4-mcp.exe`)**: Standard JSON-RPC 2.0 stdio MCP server compatible with Claude Desktop, Cursor, Gemini CLI, and VS Code.

## Build from Source

```bash
cargo test --release
cargo build --release --bins
```

## License

Released under the **[MIT License](LICENSE)** — free to use, modify, and share on GitHub.