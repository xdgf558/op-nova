#!/usr/bin/env python3
"""Assemble examples/starfall-trail-3d/plan.json from modular src/*.js files."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SRC_FILES = [
    "src/01_data.js",
    "src/02_render3d.js",
    "src/03_sim.js",
    "src/04_ui.js",
]

def main() -> None:
    parts = []
    for rel in SRC_FILES:
        p = ROOT / rel
        text = p.read_text(encoding="utf-8")
        parts.append(f"// ===== {rel} =====\n{text}\n")
    code = "\n".join(parts)
    source = (ROOT / "game.md").read_text(encoding="utf-8")

    plan_doc = {
        "source": source,
        "dimension": "3D",
        "references": [],
        "plan": {
            "title": "铁履逐星 3D",
            "pitch": "风格化 3D 微缩模型战场坦克动作射击：5 款专属战车、6 大生态战区 36 关、4 大战术模式与 6 位立体首领、无尽星潮肉鸽芯片与每日特勤。",
            "game": {
                "kind": "script",
                "portrait": False,
                "goal": "驾驶 5 款 3D 微缩战车通关 6 大战区 36 关，冲刺无尽星潮与每日特勤。",
                "controls": "WASD/方向键或触屏摇杆移动，鼠标/空格开火，E/Q 释放战术大招，ESC 暂停。",
                "systems": [
                    "5 款独立炮塔 3D 战车与 6 维工坊技能树",
                    "6 大微缩生态地貌 × 36 关四大战术模式与 6 位关底首领",
                    "无尽星潮倒计时与每 10 波 3 选 1 战场芯片肉鸽",
                    "每日特勤 8 大词条与 12 档月度战令涂装",
                    "B 站评论区 #SF3 战书挑战码与 7 首原声音乐",
                ],
                "code": code,
            },
            "tasks": [
                {
                    "role": "hero_tank",
                    "kind": "model",
                    "name": "铁履微缩战车编队",
                    "brief": "5 款风格化微缩模型 3D 战车：山猫轻坦、炎龙喷火、雷网布雷、苍穹磁轨、蜂后母车，支持独立旋转炮塔、后坐力炮管与星陨鎏金限定涂装。",
                },
                {
                    "role": "diorama_world",
                    "kind": "model",
                    "name": "六大微缩生态沙盘",
                    "brief": "松溪林道、赤砂古道、雾湾水岸、霜岭冰原、暮矿焦土、星陨要塞 6 套立体桌游微缩底座与专属地貌机制。",
                },
                {
                    "role": "tactical_hud",
                    "kind": "image",
                    "name": "指挥所战术 UI 与全套系统",
                    "brief": "高对比微缩模型指挥台 HUD，覆盖 3D 旋转大厅、36 关战役图谱、3D 商城、工坊改造、无尽星潮、每日特勤、12 档战令与设置中心。",
                },
            ],
        },
    }

    out_path = ROOT / "plan.json"
    out_path.write_text(json.dumps(plan_doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote {out_path} ({out_path.stat().st_size:,} bytes; code {len(code.encode('utf-8')):,} bytes)")

if __name__ == "__main__":
    main()
