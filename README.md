# Local AI Studio

One window for AI on your own Windows PC: chat, code, pictures, video, 3D objects, music and a
gallery of everything you make. Your prompts and files stay on your computer.

## Download

Get the latest build from [Releases](../../releases):

- `LocalAIStudio.exe` - run it directly, nothing to install. Needs the Microsoft WebView2 runtime,
  which Windows 11 and up-to-date Windows 10 already have.
- `Local AI Studio_..._x64-setup.exe` - installer; fetches WebView2 if it is missing.

The builds are not code-signed, so Windows SmartScreen may warn on first start
("More info", then "Run anyway").

## Requirements

- Windows 10 or 11, 64-bit.
- For chat: enough RAM or graphics memory for the model you pick. A graphics card with Vulkan
  support makes it much faster.
- For pictures, video and music: a graphics card; NVIDIA is what these engines support best.

## First start

The Settings tab opens. Everything there is optional and can be changed later.

- **Chat and code**: press **Download engine** (fetches the latest
  [llama.cpp](https://github.com/ggml-org/llama.cpp) Vulkan build), then get a `.gguf` model from
  the Models tab, which can search Hugging Face.

## Optional programs

These are separate projects with their own licences; install the ones you want.

| Program | Used for | Set in Settings |
| --- | --- | --- |
| [ComfyUI](https://github.com/comfyanonymous/ComfyUI) | pictures, video, 3D | ComfyUI folder |
| [LM Studio](https://lmstudio.ai) | chat, lyrics | LM Studio program |
| [ACE-Step 1.5](https://github.com/ace-step/ACE-Step-1.5) | music | ACE-Step address and folder |

The picture, video and 3D templates also need their model files (Models tab) and, for GGUF
models and 3D, the matching ComfyUI custom nodes.

Settings, chats and gallery notes are kept in `%APPDATA%\LocalAIStudio`. What you make is saved
in `Documents\Local AI Studio\Outputs`.

## Build from source

Needs [Rust](https://rustup.rs) with the MSVC toolchain.

```
cargo test --workspace
cd apps/desktop/src-tauri
cargo build --release          # target\release\LocalAIStudio.exe
```

For the installer: `cargo install tauri-cli --version "^2" --locked`, then `cargo tauri build`
in `apps/desktop`.

While working on the pages, set `LAH_PORTAL_UI` to the `apps/desktop/web` folder to use them
without rebuilding. `LAH_PORTAL_ROOT` moves the data folder. `cargo run -p hub-portal` serves the
studio to a browser at http://127.0.0.1:7870.

## Releasing

Push a tag such as `v0.1.0`; GitHub Actions builds both files and attaches them to the release.

## Licence

[MIT](LICENSE)
