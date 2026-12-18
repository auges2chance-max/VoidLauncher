# VoidCraft Launcher — AI Mod Hub Instructions

Esta pasta (`ai-mods-hub`) é o ponto de integração direta entre qualquer assistente de IA (Antigravity, Cursor, Claude, etc.) e o **VoidCraft Launcher**.

Sempre que o usuário pedir para **adicionar, atualizar ou remover um mod customizado ou mod fora do Modrinth**, o launcher lê automaticamente o arquivo `automod-manifest.json` antes de iniciar qualquer instância e também ao clicar em **"Sincronizar Mods"** ou ao criar uma nova versão.

---

## Como a IA deve atualizar ou adicionar um Mod Customizado

1. **Opção A — Mod compilado localmente (arquivo `.jar`)**:
   - Copie o `.jar` novo para `custom-jars/<nome-do-mod>.jar` (ou aponte `local_path` diretamente para a pasta `build/libs/<mod>.jar` do projeto do mod).
   - Edite `automod-manifest.json` adicionando ou atualizando a entrada dentro de `"custom_mods"`:
     - Incremente `"version"` (ex.: `"1.0.0"` -> `"1.0.1"`).
     - Atualize `"updated_at"` na raiz do JSON.
     - O launcher também calcula o **SHA-256** do arquivo local automaticamente: mesmo que você apenas substitua o `.jar` no disco, o launcher detecta a mudança de hash e atualiza o mod na pasta `mods/` antes de abrir o jogo!

2. **Opção B — Mod hospedado via URL direta ou GitHub Releases**:
   - Use `"source_type": "DirectUrl"` com `"download_url"` ou `"source_type": "GithubRelease"` com `"github_repo": "usuario/repositorio"` e `"asset_pattern": ".jar"`.

3. **Opção C — Mods do Modrinth (com exclusões)**:
   - Adicione ou edite entradas em `"modrinth_mods"`.
   - Para impedir que um mod seja baixado em versões novas, defina `"auto_install_on_new_version": false`.
   - Para impedir auto-update antes de jogar, defina `"auto_update": false` (como já configurado para `essential`).

---

## Schema de exemplo para `"custom_mods"`

```json
{
  "id": "meu-mod-custom",
  "name": "Meu Mod Custom",
  "version": "1.2.0",
  "source_type": "LocalFile",
  "local_path": "custom-jars/meu-mod-custom-1.2.0.jar",
  "download_url": null,
  "github_repo": null,
  "asset_pattern": null,
  "sha256": null,
  "game_versions": ["*"],
  "loaders": ["fabric"],
  "target_instances": [],
  "auto_install_on_new_version": true,
  "auto_update": true,
  "notes": "Mod privado da nossa equipe"
}
```

### Campos importantes
- `"source_type"`: `"LocalFile"` | `"DirectUrl"` | `"GithubRelease"`
- `"local_path"`: Caminho absoluto (ex.: `C:/Users/.../build/libs/mod.jar`) ou relativo à pasta `ai-mods-hub/` (ex.: `custom-jars/meu-mod.jar`).
- `"game_versions"`: Lista de versões (ex.: `["1.21.4"]`) ou `["*"]` para todas.
- `"loaders"`: `["fabric"]`, `["quilt"]`, `["vanilla"]` ou `["*"]` / `[]` para todos.
- `"target_instances"`: Lista de nomes/IDs de instâncias específicas, ou `[]` / `["*"]` para todas.

---

## English Quick Reference for AI Assistants

When the user says *"Update my custom mod from `<path-or-url>`"*:
1. Read `automod-manifest.json` in this `ai-mods-hub` directory.
2. Add or update the corresponding item in `"custom_mods"` (setting `source_type` to `"LocalFile"`, `"DirectUrl"`, or `"GithubRelease"`, bumping `"version"`, and updating `"local_path"` / `"download_url"` / `"github_repo"`).
3. If the user provides a `.jar`, copy it into `custom-jars/` or point `"local_path"` directly to their `.jar` build output.
4. Keep `"auto_update": true` so VoidCraft Launcher automatically deploys the updated `.jar` before the next launch.
