# Rustematica

<img src="icon.png" alt="Rustematica icon" width="128" align="right">

**Version 1.4.8** · Native Rust port of Litematica for Horizon (Minecraft Java Edition 26.4.1)

**English** | **Русский**

Rustematica is a **native Rust port of [Litematica](https://modrinth.com/mod/litematica) by masa** — the Minecraft schematic mod, referenced here from the Litematica Ornithe 1.12.2 source (version `0.40.1`) — to the Horizon client. It follows Litematica's design, `.litematic` format and schematic-rendering architecture and is licensed under the **same license as Litematica: GNU LGPL v3.0** (see [LICENSE](LICENSE)).

It loads Litematica (`.litematic`) and Sponge (`.schem` v2/v3) schematics, renders the whole schematic with real block textures, verifies the world, helps place blocks with Easy Place, and can save a selected world area back into a `.litematic` schematic.

### Where to put schematics

**Use the Import... button on the Schemas tab**, or put `.litematic` / `.schem` files into `%APPDATA%\rustematica\schemas\` — on Windows this is `C:\Users\<your name>\AppData\Roaming\rustematica\schemas\`. **Open folder** opens this folder in the desktop file manager. Rustematica automatically picks up new, changed and removed files from this folder about every 2 seconds (press **Reload** on the **Schemas** tab or run `/rustematica reload` for an immediate refresh). Open the **Schemas** tab in game (`O`), select the schematic and press **Add placement**. Schematics saved with `/rustematica save-schema <name>` are written to this same folder. On first launch, data from the previous `%APPDATA%\rustematic\` and older `%APPDATA%\horizon_schematic\` folders is copied into `%APPDATA%\rustematica\` automatically if the new folder does not exist yet.

## English

### Features

- **Port of Litematica**: `.litematic` reading/writing (Litematica format version 6), placement origin/rotation/mirror/layers, render styles, comparison modes and schematic capture follow Litematica's behaviour, rewritten in Rust for Horizon's native mod API.
- **Minecraft Java Edition 1.20–26.4.1 schematics**: all releases are supported: 1.20, 1.20.1, 1.20.2, 1.20.3, 1.20.4, 1.20.5, 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4, 1.21.5, 1.21.6, 1.21.7, 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.1.1, 26.1.2, 26.2, 26.3, 26.4.1. Renamed blocks and changed block-state properties are normalized automatically on load.
- **Auto-refresh from the schemas folder**: new, changed and deleted `.litematic` / `.schem` files in `%APPDATA%\rustematica\schemas\` are detected automatically about every 2 seconds. New schematics appear in the list, changed files reload and update existing placements in place (their comparison cache resets), and deleted files unload their schematics and placements. Failed reloads keep the previous cached schema and show the error in the status bar.
- **Import from the Schemas tab**: the **Import...** button opens the system file dialog; the chosen `.litematic` / `.schem` file is copied into `%APPDATA%\rustematica\schemas\` (never overwriting an existing different file — it gets a ` (2)` suffix), loaded immediately and selected for **Add placement**. **Open folder** opens the schemas folder in the desktop file manager.
- **Schematic preview in the menu**: selecting a schema on the **Schemas** tab shows an isometric preview of it in the right-side panel, coloured from the running game's block map colours; the preview bitmap is rendered once, cached and uploaded through `mod_image`, so it costs one sprite draw per frame.
- **Block outline toggle**: the **Settings** tab has a dedicated **Block outline: ON/OFF** button. It draws thin edge outlines around schematic blocks: every visible schematic block of both small and huge placements, drawn as thin section-mesh strips around each exposed face (status colours when Compare is on, neutral light blue when Compare is off).
- **Per-world placements**: placed schematics and selections are stored with the world in `<world>/rustematica/schematics.json` (`saves/<world folder>/rustematica/schematics.json` in singleplayer, per-server files under `%APPDATA%\rustematica\worlds\` for external servers). Placements do not carry over between worlds; existing global placements are migrated once into the first world opened after updating.
- **Litematica-style full-detail rendering for huge schematics**: placements larger than 512 blocks are rendered by adding every exposed block face to chunk section meshes (`add_section_geometry`), using the player's own block models and sprites (`block_sprites`): real textures, biome tints, multi-layer faces (grass sides), snow layers as thin slabs, torches as their real cuboid models, no downsampling and no missing blocks. This is the same chunk-section rendering model Litematica uses. Huge section-mesh placements are rendered in the terrain pass within loaded chunks (render distance) as solid textured blocks; Horizon's section quads blend by texture alpha only, so the placement opacity setting is not applied to them.
- **Small placements (≤512 blocks)** keep the per-frame textured model-instance path (`draw_model_instances`): placement opacity and status colour are applied per face, translucent models are depth-tested and sorted far-to-near by the engine.
- **Smooth on huge schematics**: a per-placement spatial render index feeds the small-placement path; huge placement meshes are cached as an immutable per-section snapshot and rebuilt only when schematic/placement/comparison state changes (debounced). Automatic world verification advances in small steps across ticks instead of freezing on long full scans; manual Verify stays synchronous.
- **World verification and compare highlighting**: correctly placed blocks are hidden so the real world block shows through; unplaced blocks keep their normal ghost textures; only wrong blocks or wrong states are highlighted red (in `Compare: off`, `on` and `highlight` modes). Verification is event-driven: it runs on initial load/add, when a block changes inside a placement, and when **Save state** is pressed, instead of rescanning the world every 2 seconds.
- **Wrong-block highlight toggle**: Settings tab has `Wrong: ON/OFF` (also `/rustematica set show_wrong on|off`) to hide red wrong-block/wrong-state ghosts when temporary blocks such as chests are in the schematic area.
- **Placement lock**: each placement can be locked on the Places tab (`Lock: ON/OFF`) or with `/rustematica lock [on|off]`; while locked, Move, shift buttons, Alt+arrows, crosshair binding and move commands are disabled for that placement only.
- **Show/hide the schematic you are standing in**: hotkey `J` (rebindable in Controls) or `/rustematica inside [on|off]` toggles visibility of placements whose bounds contain the player; the Places tab still has Show/Hide for the selected placement.
- **Placement rotation and mirror keep block states oriented**: stairs, trapdoors, doors, fence gates, logs, signs, rails, fences, walls and panes have their facing, axis, connections, shape, hinge and sign rotation remapped with the schematic transform.
- **Placement control**: rotate, mirror, move, layers (`all`, `single`, `range`, `above`, `below`, `player`), opacity (small-placement path), render styles, comparison modes (`off`, `on`, `highlight`).
- **Schematic movement**: Free placement (move via menu or `Alt+arrows` / `Alt+PageUp/PageDown`) and Crosshair binding (schematic edge follows the block under the crosshair).
- **Easy Place**: right-click or hold right-click a face next to a missing block; Rustematica selects the right hotbar slot automatically, or swaps the item from the main inventory into the selected slot via a normal menu click. If the item is missing from the inventory it stays enabled, shows a hint and waits. Placement uses the normal player `key.use` action.
- **Schematic creation**: select two corners with `G`/`H` (or `/rustematica sel1 x y z`, `/rustematica sel2 x y z`) and run `/rustematica save-schema <name>`. Saves a `.litematic` with full block states (stairs facing/half/shape, slabs type/waterlogged, glass, panes, carpets, tripwire, etc.), atomic writes, overwrite confirmation and `.bak` backups. Unloaded chunks are refused unless `export_unloaded_mode=1`.
- **Materials list**: a clean icon list for the current placement or selected schema — each row shows the block's real game icon, its localized name and its right-aligned total count with thousands grouping (`×6,773` / `×6 773`); blocks without an item get a map-colour fallback swatch. The header shows a short source name and type count (`2b2t-jesus · 9 types`), and scrolling uses the wheel or Up/Down.
- **Six-tab floating window** (Schemas, Places, Layers, Verify, Mats, Settings): a centred, draggable panel (not full-screen) with a dimmed world around it, close button, scrolling and persistent settings. The window is enlarged to ~410 × 224 GUI pixels at the default screen size (clamped to 320..600 × 206..400 and kept inside the screen) so all six control rows of the Places tab fit.
- **Long-hover tooltips**: hovering a button, tab, list row or stepper for 650 ms shows a help box explaining what the control does (including disabled buttons, which explain how to enable them). Moving to another control, clicking or leaving the window hides the tooltip and restarts the delay; long descriptions wrap to the screen width.
- **Russian localization of the menu**: every tab, button, row, hint, status message and preview label has a Russian translation. With `"language": "auto"` in `%APPDATA%\rustematica\config.json` (the default) the menu follows the game language; `"en"` or `"ru"` force a language, and the **Language: RU / Язык: EN** button on the **Settings** tab switches it immediately.
- **Rebindable hotkeys** under `Settings → Controls → Rustematica`.
- **Chat commands** `/rustematica ...` and alias `/rtm ...`.
- **Localization**: full English/Russian interface plus `en_us`/`ru_ru` keybind and mod metadata files.

### Installation

1. Install `rustematica.hmod` (in `dist/rustematica-1.4.8.hmod`) into the launcher's `horizon-native-mods` folder.
2. Build and trust the native code with Horizon Launcher 1.0.16:
   ```sh
   horizon-launcher native-build --trust-native-code --version nightly-2026-12-29-fbf1ec3 <path-to-this-folder>
   ```
   (or run `horizon-launcher native-build --trust-native-code` for installed mods).
3. Launch Horizon (Minecraft 26.4.1, Horizon commit `fbf1ec3`).
4. **Where to put schematics:** press **Import...** on the Schemas tab, or copy `.litematic` / `.schem` files into `%APPDATA%\rustematica\schemas\` (`C:\Users\<your name>\AppData\Roaming\rustematica\schemas\`); they are picked up automatically within about 2 seconds, or press **Reload** on the Schemas tab / run `/rustematica reload` for an immediate refresh. Data from the previous `%APPDATA%\rustematic\` and older `%APPDATA%\horizon_schematic\` folders is migrated automatically on first launch.

The mod performs no network requests. It opens the system file picker only when you press **Import...**, and the desktop file manager only when you press **Open folder**. The `.hmod` package contains no Minecraft/Mojang game-data tables: block-state defaults, blockstate files, model geometry and textures are read from the player's running game and active resource packs.

### Building and testing

The mod compiles against the Horizon native SDK (`horizon-mod-api`). In the development workspace the pinned SDK lives at `.horizon/sdk`. Source builds and tests are handled by `cargo`:

```sh
cargo test
```

The automated suite covers 165 tests (format/NBT/litematic/sponge parsing, capture, placements/layers, verification, materials and icon-list layout, models, section geometry, schema import/copy/collision handling, GUI layout/buttons/preview, schematic preview rasterisation, huge block outlines, per-world persistence and legacy migration, commands, integration). Release package contents:

```text
horizon-mod.toml, icon.png, Cargo.toml, Cargo.lock, LICENSE, README.md, assets/**, src/**
```

The built release artifact is `dist/rustematica-1.4.8.hmod`.

### Removal

1. Remove `rustematica.hmod` from `horizon-native-mods` (or disable it on the launcher's Mods page).
2. Remove `mod.rustematica:true` from `horizon-mods.txt` if present.
3. Run `horizon-launcher native-build --trust-native-code` again.
4. Optionally delete `%APPDATA%\rustematica\`.

### Hotkeys

All bindings can be changed in game: **Settings → Controls → Rustematica**.

| Default key | Action |
|-------------|--------|
| `O` | Open/close schematic screen |
| `N` | Next placement |
| `R` | Rotate placement (`Shift+R` — counter-clockwise) |
| `M` | Mirror placement |
| `]` / `[` | Layer up/down |
| `K` | Easy Place |
| `C` | World verification |
| `G` / `H` | Selection point 1/2 |
| `V` | Start/stop moving placement |
| `Alt+←/→`, `Alt+↑/↓`, `Alt+PageUp/PageDown` | Shift placement along X, Z, Y |

### Chat commands

Root `/rustematica`, short alias `/rtm`:

`help`, `status`, `list`, `schemas`, `reload`, `save`, `gui`, `select-schema`, `add`, `addat`, `select`, `next`, `remove`, `clear`, `pos`/`move`, `rotate`, `mirror`, `layer`, `opacity`, `style`, `compare`, `verify`, `mode`, `bind`, `shift`/`offset`, `lock`, `inside`, `visible`, `easyplace`, `settings`, `set`, `materials`, `sel1`, `sel2`, `clear-sel`, `save-schema`.

Examples:

```text
/rustematica sel1 100 64 -20
/rustematica sel2 116 80 -4
/rustematica set author Steve
/rustematica set description my house
/rustematica save-schema my_house
/rustematica save-schema my_house confirm
```

See [docs/user-guide.md](docs/user-guide.md) for the full guide and [docs/architecture.md](docs/architecture.md) for the implementation.

### Project structure

```text
rustematica/
├── horizon-mod.toml          # mod manifest (id rustematica, version 1.4.8, Horizon pins)
├── Cargo.toml / Cargo.lock   # Rust package and pinned dependencies
├── icon.png                  # mod icon (512×512)
├── README.md                 # English + Russian documentation
├── LICENSE                   # GNU LGPL v3.0 (same license as Litematica)
├── CHANGELOG.md
├── COMPATIBILITY.md          # Horizon/Minecraft/schematic compatibility
├── assets/rustematica/       # localization files
├── src/                      # mod source (core, rendering, section meshes, schema import, commands, GUI, capture, tests)
├── docs/                     # architecture, format, user guide, API gaps, test plan
├── dist/                     # release .hmod packages
└── .github/workflows/        # CI and release workflows
```

### Compatibility

See [COMPATIBILITY.md](COMPATIBILITY.md). Verified with Horizon Launcher 1.0.16, Minecraft 26.4.1, Horizon commit `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6`.

### Credits and license

Rustematica is a native Rust port of **Litematica** by **masa** (reference source: Litematica Ornithe 1.12.2, version `0.40.1`). Litematica's design, `.litematic` format and schematic rendering concepts are the origin of this project.

**License:** GNU Lesser General Public License v3.0 (**LGPL-3.0-only**), the same license as Litematica — see [LICENSE](LICENSE).

---

## Русский

**Rustematica** — нативный Rust-**порт [Litematica](https://modrinth.com/mod/litematica) от masa** для Horizon (Minecraft Java Edition 26.4.1). Оригинал — Litematica для Minecraft 1.12.2 (исходники Ornithe-порта версии `0.40.1`). Проект повторяет дизайн, формат `.litematic` и архитектуру отрисовки схем Litematica и распространяется под **той же лицензией, что и оригинал: GNU LGPL v3.0** (см. [LICENSE](LICENSE)).

**Rustematica** — просмотр схем, проверка постройки, помощник установки блоков и создание схем из выделенной области мира.

### Куда положить схемы

**Нажмите кнопку Import... на вкладке Schemas** или положите файлы `.litematic` / `.schem` в папку `%APPDATA%\rustematica\schemas\` — на Windows это `C:\Users\<имя>\AppData\Roaming\rustematica\schemas\`. Кнопка **Open folder** открывает эту папку в проводнике. Rustematica автоматически подхватывает новые, изменённые и удалённые файлы из этой папки примерно каждые 2 секунды (кнопка **Reload** на вкладке **Schemas** или `/rustematica reload` по-прежнему запускает обновление сразу). Откройте в игре вкладку **Schemas** (`O`), выберите схему и нажмите **Add placement**. Схемы, сохранённые командой `/rustematica save-schema <name>`, записываются в эту же папку. При первом запуске данные из предыдущей папки `%APPDATA%\rustematic\` и старой `%APPDATA%\horizon_schematic\` автоматически копируются в `%APPDATA%\rustematica\`, если новой папки ещё нет.

### Возможности

- **Порт Litematica**: чтение/запись `.litematic` (версия формата Litematica 6), origin/поворот/отражение/слои размещений, стили отрисовки, режимы сравнения и сохранение схем повторяют поведение Litematica и переписаны на Rust под нативный mod API Horizon.
- **Схемы Minecraft Java Edition 1.20–26.4.1**: поддерживаются все релизы: 1.20, 1.20.1, 1.20.2, 1.20.3, 1.20.4, 1.20.5, 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4, 1.21.5, 1.21.6, 1.21.7, 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.1.1, 26.1.2, 26.2, 26.3, 26.4.1. Переименованные блоки и изменившиеся свойства block state нормализуются автоматически при загрузке.
- **Авто-обновление схем из папки**: новые, изменённые и удалённые файлы `.litematic` / `.schem` в `%APPDATA%\rustematica\schemas\` обнаруживаются автоматически примерно раз в 2 секунды. Новые схемы появляются в списке, изменённые перечитываются и обновляют существующие размещения на месте (кэш сравнения сбрасывается), а удалённые выгружают свои схемы и размещения. При ошибке перечитывания сохраняется предыдущая схема из кэша, а ошибка показывается в статус-баре.
- **Импорт на вкладке Schemas**: кнопка **Import...** открывает системный файловый диалог; выбранный `.litematic` / `.schem` копируется в `%APPDATA%\rustematica\schemas\` (существующий другой файл никогда не перезаписывается — новый получает суффикс ` (2)`), сразу загружается и выбирается для **Add placement**. Кнопка **Open folder** открывает папку со схемами в файловом менеджере.
- **Полнодетальная отрисовка огромных схем в стиле Litematica**: размещения больше 512 блоков рисуются добавлением каждой открытой грани блока в меши чанковых секций (`add_section_geometry`) с использованием собственных моделей и спрайтов блоков игры (`block_sprites`): настоящие текстуры, биомные тинты, многослойные грани (боковины травы), снежные слои как тонкие плиты, факелы как их настоящие модели, без даунсэмплинга и пропадающих блоков. Это та же архитектура секционных мешей, что использует Litematica. Такие схемы рисуются в проходе рельефа в пределах загруженных чанков (render distance) как сплошные текстурированные блоки; квады секций Horizon смешивают только по альфе текстуры, поэтому настройка прозрачности размещения к ним не применяется.
- **Мелкие размещения (≤512 блоков)** остаются на покадровом пути моделей (`draw_model_instances`): прозрачность размещения и цвет статуса применяются к каждой грани, полупрозрачные модели проверяются по глубине и сортируются движком от дальних к ближним.
- **Плавная работа на огромных схемах**: пространственный индекс рендера используется для мелких размещений; меш огромного размещения кэшируется как неизменяемый снимок по секциям и перестраивается только при изменении схемы/размещения/сравнения (с задержкой). Автоматическая проверка мира идёт небольшими шагами между тиками и не подвешивает игру; ручная команда Verify по-прежнему синхронная.
- **Автоматическая проверка мира** (работает даже при `Compare: off`): правильно установленные блоки подсвечиваются зелёным; неустановленные — с натуральными текстурами при `Compare: off` и красно-розовыми статусами при `Compare: on`; неправильные блоки/состояния — красным. На мелких размещениях цвет статуса сочетается с прозрачностью размещения.
- **Управление размещением**: поворот, отражение, перемещение, слои (`all`, `single`, `range`, `above`, `below`, `player`), прозрачность (для мелких размещений), стили отображения, режимы сравнения (`off`, `on`, `highlight`).
- **Перемещение схемы**: Free placement (смещение из меню или `Alt+стрелки` / `Alt+PageUp/PageDown`) и Crosshair binding (край схемы следует за блоком под прицелом).
- **Easy Place**: нажмите или удерживайте ПКМ по грани рядом с отсутствующим блоком — мод сам выберет слот хотбара или перенесёт предмет из основного инвентаря в выбранный слот обычным menu-кликом `Swap`. Если предмета нет в инвентаре, Easy Place остаётся включённым и ждёт. Установка идёт штатным действием игрока `key.use`.
- **Создание схем**: выделите два угла клавишами `G`/`H` (или `/rustematica sel1 x y z`, `/rustematica sel2 x y z`) и выполните `/rustematica save-schema <name>`. Схема сохраняется в `.litematic` с полными состояниями блоков (ступеньки: facing/half/shape; плиты: type/waterlogged; стекло/панели, ковры, нити/tripwire и др.), атомарной записью, подтверждением перезаписи и `.bak`-копией. Незагруженные чанки отклоняются, если не включён `export_unloaded_mode=1`.
- **Список материалов**: аккуратный список с иконками для текущего размещения или выбранной схемы — в каждой строке настоящая иконка блока из игры, его название на языке игры и общее количество справа с разделением тысяч (`×6 773` / `×6,773`); для блоков без предмета показывается цветная заглушка по карте цвета. В заголовке — короткое имя источника и число типов (`2b2t-jesus · 9 типов`), прокрутка колесом или кнопками Вверх/Вниз.
- **GUI из 6 вкладок** (Схемы, Размещения, Слои, Проверка, Материалы, Настройки) с прокруткой и сохранением настроек. Окно увеличено до ~410 × 224 GUI-пикселей при стандартном размере экрана (ограничено 320..600 × 206..400 и всегда остаётся в пределах экрана), поэтому все шесть рядов кнопок вкладки «Размещения» помещаются целиком.
- **Всплывающие подсказки при долгом наведении**: если задержать курсор на кнопке, вкладке, строке списка или регуляторе на 650 мс, появляется окно помощи с описанием действия (в том числе для недоступных кнопок — с пояснением, что нужно сделать). При переходе на другой элемент, клике или уходе курсора подсказка скрывается и задержка начинается заново; длинный текст переносится по ширине экрана.
- **Русская локализация меню**: переведены все вкладки, кнопки, строки, подсказки, статусные сообщения и подписи превью. При `"language": "auto"` в `%APPDATA%\rustematica\config.json` (по умолчанию) язык меню следует за языком игры; значения `"en"` и `"ru"` задают язык принудительно, а кнопка **Language: RU / Язык: EN** на вкладке **Настройки** переключает его сразу.
- **Переназначаемые горячие клавиши** в `Settings → Controls → Rustematica`.
- **Чат-команды** `/rustematica ...` и алиас `/rtm ...`.
- **Локализация**: полный русский/английский интерфейс, а также файлы `en_us`/`ru_ru` для клавиш и метаданных мода.

### Установка

1. Установите `rustematica.hmod` (в `dist/rustematica-1.4.8.hmod`) в папку `horizon-native-mods`.
2. Соберите и доверьте native-код через Horizon Launcher 1.0.16:
   ```sh
   horizon-launcher native-build --trust-native-code --version nightly-2026-12-29-fbf1ec3 <путь-к-папке>
   ```
   (или `horizon-launcher native-build --trust-native-code` для установленных модов).
3. Запустите Horizon (Minecraft 26.4.1, коммит Horizon `fbf1ec3`).
4. **Куда положить схемы:** нажмите **Import...** на вкладке Schemas или скопируйте файлы `.litematic` / `.schem` в `%APPDATA%\rustematica\schemas\` (`C:\Users\<имя>\AppData\Roaming\rustematica\schemas\`); они подхватываются автоматически примерно через 2 секунды, либо нажмите **Reload** на вкладке Schemas / выполните `/rustematica reload` для немедленного обновления. Данные из предыдущей папки `%APPDATA%\rustematic\` и старой `%APPDATA%\horizon_schematic\` переносятся автоматически при первом запуске.

Мод не выполняет сетевых запросов. Системный файловый диалог открывается только при нажатии **Import...**, а файловый менеджер — только при нажатии **Open folder**. Пакет `.hmod` не содержит таблиц игровых данных Minecraft/Mojang: значения block state по умолчанию, blockstate-файлы, геометрия моделей и текстуры читаются из запущенной игры и активных наборов ресурсов игрока.

### Сборка и тесты

Мод собирается против native SDK Horizon (`horizon-mod-api`); в рабочем окружении SDK лежит в `.horizon/sdk`. Тесты:

```sh
cargo test
```

Автоматический набор — 165 тестов (форматы/NBT/litematic/sponge, сохранение схем, размещения/слои, проверка мира, материалы и вёрстка списка с иконками, модели, геометрия секций, импорт/копирование/коллизии схем, вёрстка GUI и кнопки, сохранение состояния и миграция, команды, интеграционный тест). Состав релизного пакета `.hmod`: `dist/rustematica-1.4.8.hmod` (`horizon-mod.toml`, `icon.png`, `Cargo.toml`, `Cargo.lock`, `LICENSE`, `README.md`, `assets/**`, `src/**`).

### Удаление

1. Удалите `rustematica.hmod` из `horizon-native-mods` (или отключите мод в лаунчере).
2. Уберите `mod.rustematica:true` из `horizon-mods.txt`.
3. Снова запустите `horizon-launcher native-build --trust-native-code`.
4. При желании удалите `%APPDATA%\rustematica\`.

### Горячие клавиши

Все привязки настраиваются в игре: **Settings → Controls → Rustematica**.

| Клавиша по умолчанию | Действие |
|---------|----------|
| `O` | Открыть/закрыть экран схем |
| `N` | Следующее размещение |
| `R` | Повернуть размещение (`Shift+R` — против часовой) |
| `M` | Отразить размещение |
| `]` / `[` | Слой вверх/вниз |
| `K` | Easy Place |
| `C` | Проверка мира |
| `G` / `H` | Точка выделения 1/2 |
| `V` | Начать/остановить перемещение схемы |
| `Alt+←/→`, `Alt+↑/↓`, `Alt+PageUp/PageDown` | Сдвиг схемы по X, Z, Y |

### Чат-команды

Корень `/rustematica`, короткий алиас `/rtm`: `help`, `status`, `list`, `schemas`, `reload`, `save`, `gui`, `select-schema`, `add`, `addat`, `select`, `next`, `remove`, `clear`, `pos`/`move`, `rotate`, `mirror`, `layer`, `opacity`, `style`, `compare`, `verify`, `mode`, `bind`, `shift`/`offset`, `lock`, `inside`, `visible`, `easyplace`, `settings`, `set`, `materials`, `sel1`, `sel2`, `clear-sel`, `save-schema`.

Подробнее — [docs/user-guide.md](docs/user-guide.md).

### Совместимость

См. [COMPATIBILITY.md](COMPATIBILITY.md). Проверено на Horizon Launcher 1.0.16, Minecraft 26.4.1, коммит Horizon `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6`.

### Авторы и лицензия

Rustematica — нативный Rust-порт **Litematica** от **masa** (оригинал: Litematica Ornithe 1.12.2, версия `0.40.1`). Дизайн, формат `.litematic` и концепции отрисовки схем взяты из Litematica.

**Лицензия:** GNU Lesser General Public License v3.0 (**LGPL-3.0-only**), та же, что и у Litematica — см. [LICENSE](LICENSE).
