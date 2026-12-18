# VoidCraft Launcher

A private, non-commercial desktop launcher for **Minecraft: Java Edition** built with **Tauri v2 (Rust)** and **React + TypeScript**.

## Features

- **Microsoft Account Authentication:** Official OAuth 2.0 Authorization Code + PKCE flow in the system browser (`http://localhost` loopback), Xbox Live & XSTS verification, Minecraft Java ownership check (`entitlements/mcstore`), and automatic token refresh — passwords are never seen or stored.
- **Official Launcher Integration Mode:** Supports syncing isolated Fabric/Quilt instances directly with the official Minecraft Launcher profiles.
- **Auto-Mod & Auto-Update:** Automatically installs configured Modrinth mods when creating new Minecraft versions (with per-mod exclusions such as Essential) and updates mods via Modrinth's batch hash API before launch.
- **Direct Modrinth & CurseForge Browser:** Search and install mods (or pick specific mod versions) straight into any instance's `mods/` folder.
- **AI Mod Hub:** Local manifest (`ai-mods-hub/automod-manifest.json`) with SHA-256 change detection for custom/private mods.
- **Interactive 3D Skin & Cosmetics Viewer:** Real-time 3D character viewer (`skinview3d` + Three.js) displaying official Mojang skins and customizable cosmetics.

## Tech Stack

- **Backend:** Rust, Tauri v2, `tokio`, `reqwest`
- **Frontend:** React 19, TypeScript, Vite, `skinview3d`, `three`
