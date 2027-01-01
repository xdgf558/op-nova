# 潮汐港 · Harbor Shift

在项目中心选择「潮汐港」并按 F5，即可试玩这款离线经营游戏。12 次行动赚到 90 枚金币即可通关。委托有两页，每单只送一次。缺货时点委托查看差额。修改数值和恢复快照的步骤见[工作台指南](../../docs/station-05.md)。

Choose **Harbor Shift** in the project center, then press **F5** to play. To create a fresh editable project from the command line, use a destination that does not exist yet.

```sh
op-nova --project Harbor project '{"op":"create","template":"harbor"}'
op-nova --project Harbor preview
op-nova --project Harbor package '{"target":"web"}'
```

Earn 90 coins in 12 moves. Start with one of each good. Stock two units or ship an order in one move. Each port accepts a single delivery. Tap a short order to see what is missing. Flip the page to compare six offers. The last move ends the shift and stores the best score.

| 操作 / Action | 键盘 / Keys |
| --- | --- |
| 补货 / Stock citrus, fish or tea | 1, 2, 3 |
| 交付 / Ship the first, second or third visible order | Q, W, E |
| 翻页 / Change page | ←, → |
| 撤销 / Undo before the last move | U |
| 切换语言 / Switch language | L |
| 音效 / Toggle effects | M |

The generator copies [main.js](main.js) into `scripts/main.js` and sets the initial language. Edit `MOVES`, `GOAL`, `RESTOCK` and `PORTS` in the generated script. Use short port names, quantities in citrus, fish, tea order and whole coin values. Update `game.json` for the desktop goal and controls. Use the project's history panel to save a snapshot before editing.

The `harbor` slot stores choices, page, best score, language and sound preference. Increment `saveVersion` in `nova.json` when a rules change makes old choices incompatible. The game leaves unrecognized slots untouched. A session-only warning means progress may be lost on reload. Web saves depend on the browser and origin. Preview and release use separate saves. If another window has written a newer save, **Play again (unsaved)** starts a fresh shift with 12 moves and no disk access for progress. Reopen the game to load the last successful save.

The Web export fits the available viewport. The native desktop prototype has a fixed design orientation. Set `game.portrait` to `true` in `game.json` for a portrait build. The harbor art is drawn with the engine's 2D primitives. The two included short effects are synthesized wood and metal impacts.

Run `node scripts/station/harbor.cjs` from the repository to verify the stock rules and save recovery. Run `node scripts/check-harbor.cjs /path/to/op-nova` with Playwright Core, Chrome and WebKit installed for full browser tests.
