// ============================================================================
// 铁履逐星 · 星启 3D 微缩战棋版 (STARFALL TRAIL · MINIATURE 3D)
// Module 01: Core Configs, 5 Tanks, 6 Biomes, 36 Missions, Bosses, Chips, Daily, Season
// ============================================================================
const W = 1280, H = 720;
// Logical arena matches classic 900x510 mapped into 3D miniature tabletop 30 x 17 units!
const ARENA_W = 900, ARENA_H = 510;
const SCALE3D = 1 / 30; // 900px -> 30.0 units (-15..+15), 510px -> 17.0 units (-8.5..+8.5)
const wx = (x) => (x - ARENA_W * 0.5) * SCALE3D;
const wz = (y) => (y - ARENA_H * 0.5) * SCALE3D;

const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
const dist2 = (ax, ay, bx, by) => (ax - bx) * (ax - bx) + (ay - by) * (ay - by);
const lerp = (a, b, t) => a + (b - a) * t;

const TANKS = [
  {
    id: "scout", name: "山猫轻坦", code: "LT-01", role: "标准主炮", price: 0,
    fire: 1.0, armor: 1.0, speed: 1.0,
    bodyCol: "#38b67a", accentCol: "#ffd026", darkCol: "#1e3a32", turretCol: "#46cf8d",
    ultName: "极速折跃", ultShort: "折跃齐射", ultDesc: "无敌冲刺并齐射 5 枚追踪星隼导弹", ultCol: "#00c6ff",
    desc: "全兼容主战平台，主炮与星隼导弹/震环双副武装齐全。",
  },
  {
    id: "flame", name: "熔岩喷火", code: "FT-06", role: "近战喷火", price: 1200,
    fire: 1.18, armor: 1.14, speed: 0.95,
    bodyCol: "#e84b3a", accentCol: "#ff9e2c", darkCol: "#3a1b1b", turretCol: "#ff6247",
    ultName: "熔核爆燃", ultShort: "熔核火环", ultDesc: "360° 立体火环击退近敌并引燃全场", ultCol: "#ff762a",
    desc: "锥形立体火流持续灼烧点燃，近战清场与反自爆利器。",
  },
  {
    id: "mine", name: "铁砧布雷", code: "ML-09", role: "地雷封锁", price: 2800,
    fire: 0.88, armor: 1.28, speed: 0.90,
    bodyCol: "#7c5ce6", accentCol: "#38e4ff", darkCol: "#262044", turretCol: "#9678ff",
    ultName: "电磁雷阵", ultShort: "电磁雷阵", ultDesc: "瞬间布设 5 枚感压雷并令全场减速 3 秒", ultCol: "#a86cff",
    desc: "行驶自动布雷封锁路口，核心守卫与据点夺旗战神。",
  },
  {
    id: "rail", name: "苍穹磁轨", code: "RG-04", role: "狙击穿甲", price: 5500,
    fire: 1.38, armor: 1.04, speed: 0.97,
    bodyCol: "#d8e6f5", accentCol: "#00e4ff", darkCol: "#24344c", turretCol: "#eef6ff",
    ultName: "天穹贯穿炮", ultShort: "天穹激光", ultDesc: "全屏超导磁轨光束直线贯穿重甲与掩体", ultCol: "#00e4ff",
    desc: "直线穿透磁轨激光，一发串烧重甲编队并击穿木箱。",
  },
  {
    id: "drone", name: "蜂后母车", code: "DR-12", role: "无人机召唤", price: 9000,
    fire: 0.96, armor: 1.20, speed: 1.03,
    bodyCol: "#c852e8", accentCol: "#ffd84a", darkCol: "#311a44", turretCol: "#dd74ff",
    ultName: "蜂群狂暴", ultShort: "蜂群狂暴", ultDesc: "8 秒内额外召唤 3 架金翼僚机射速翻倍", ultCol: "#d884ff",
    desc: "自带 2-4 架立体盘旋自律僚机点射拦截，大招狂暴清场。",
  },
];
const TANK_BY_ID = Object.fromEntries(TANKS.map((t) => [t.id, t]));

const RESEARCH_TREES = {
  missile: [
    { key: "turn", name: "星舵核心", desc: "提高追踪星隼弹转向速度", cap: 3 },
    { key: "splash", name: "星屑回声", desc: "命中触发范围溅射伤害", cap: 3, req: "turn" },
    { key: "cooldown", name: "连星节拍", desc: "缩短导弹自动齐射冷却", cap: 3, req: "turn" },
  ],
  pulse: [
    { key: "radius", name: "波纹核心", desc: "扩大震环脉冲波打击半径", cap: 3 },
    { key: "damage", name: "共鸣增幅", desc: "提高震环脉冲爆炸伤害", cap: 3, req: "radius" },
    { key: "cooldown", name: "叠波节拍", desc: "缩短震环发射器冷却", cap: 3, req: "radius" },
  ],
  flame: [
    { key: "core", name: "熔心核心", desc: "提高火焰直喷灼烧伤害", cap: 3 },
    { key: "range", name: "烈焰扩散", desc: "延长喷射射程与扇形张角", cap: 3, req: "core" },
    { key: "burn", name: "余烬复燃", desc: "延长敌军持续燃烧伤害", cap: 3, req: "core" },
  ],
  mine: [
    { key: "core", name: "布雷核心", desc: "大幅提升地雷爆破伤害", cap: 3 },
    { key: "count", name: "连装弹鼓", desc: "提高地雷上限并加快布雷", cap: 3, req: "core" },
    { key: "blast", name: "破片装药", desc: "扩大地雷引爆范围半径", cap: 3, req: "core" },
  ],
  rail: [
    { key: "core", name: "磁轨充能", desc: "提升穿透激光狙击威力", cap: 3 },
    { key: "beam", name: "超导扩束", desc: "加宽光束并对重甲/首领增伤", cap: 3, req: "core" },
    { key: "charge", name: "极速电容", desc: "缩短磁轨炮蓄力冷却间隔", cap: 3, req: "core" },
  ],
  drone: [
    { key: "core", name: "僚机编队", desc: "强化僚机火力，满级常驻 4 架", cap: 3 },
    { key: "rate", name: "蜂群射速", desc: "提升僚机索敌射程与射速", cap: 3, req: "core" },
    { key: "guard", name: "拦截护航", desc: "加速 OD 充能并延长狂暴时间", cap: 3, req: "core" },
  ],
};

const BIOMES = [
  {
    id: 1, name: "松溪谷地", en: "PINE CREEK", terrain: "溪谷渡桥", hazard: "隐蔽草丛",
    tip: "驶入立体松溪草丛可隐蔽身形，大幅缩短敌军索敌距离。",
    accent: "#40e088", bgm: "bgm_pine",
    floorA: "#4c7d49", floorB: "#437141", rim: "#2a3f34", fog: "#132229",
    light: [-0.42, 0.90, 0.38], amb: 0.48, propCol: "#2e6b3a", rockCol: "#6d757d",
  },
  {
    id: 2, name: "赤砂驿道", en: "AMBER TRAIL", terrain: "沙丘驿道", hazard: "流沙陷阱",
    tip: "流沙漩涡会减慢战车移速，但炮弹可无阻飞越。",
    accent: "#ffd026", bgm: "bgm_amber",
    floorA: "#c79458", floorB: "#b8844c", rim: "#5b3b28", fog: "#2b1c17",
    light: [-0.55, 0.82, 0.30], amb: 0.50, propCol: "#7c9442", rockCol: "#995c3c",
  },
  {
    id: 3, name: "雾湾湿地", en: "MISTWATER", terrain: "潮汐浅池", hazard: "浅滩水域",
    tip: "浅滩水池阻挡战车通行，但炮弹可隔水对射掩护走位。",
    accent: "#00c6ff", bgm: "bgm_mist",
    floorA: "#4c6c70", floorB: "#426166", rim: "#21333c", fog: "#101e29",
    light: [-0.36, 0.88, 0.45], amb: 0.46, propCol: "#2f6b5c", rockCol: "#566875",
  },
  {
    id: 4, name: "霜岭隘口", en: "FROST PASS", terrain: "冰裂山口", hazard: "滑行冰面",
    tip: "驶上冰川冰面可提速惯性漂移，甩尾躲避密集弹幕。",
    accent: "#84deff", bgm: "bgm_frost",
    floorA: "#8db4cb", floorB: "#7ea6be", rim: "#36506b", fog: "#162436",
    light: [-0.32, 0.92, 0.42], amb: 0.54, propCol: "#3a7d8a", rockCol: "#5a7c96",
  },
  {
    id: 5, name: "暮光矿区", en: "DUSK QUARRY", terrain: "露天矿轨", hazard: "电磁闸门",
    tip: "矿区红色激光闸门定时启闭，抓准开启窗口突袭穿插。",
    accent: "#ff6256", bgm: "bgm_battle",
    floorA: "#585663", floorB: "#4d4b58", rim: "#2b2836", fog: "#1d1724",
    light: [-0.52, 0.80, 0.42], amb: 0.44, propCol: "#705948", rockCol: "#68585e",
  },
  {
    id: 6, name: "星陨要塞", en: "STARFALL KEEP", terrain: "星形棱堡", hazard: "天降陨石",
    tip: "要塞周期触发天降陨石红圈预警，坠落冲击敌我通吃！",
    accent: "#b672ff", bgm: "bgm_starfall",
    floorA: "#36334f", floorB: "#2e2b45", rim: "#1c1830", fog: "#0e0c1f",
    light: [-0.38, 0.88, 0.46], amb: 0.42, propCol: "#6f44c7", rockCol: "#4a436e",
  },
];

const MODE_META = {
  annihilate: { id: "annihilate", name: "歼灭战", short: "歼灭", col: "#ffd026", desc: "清剿全部来袭敌军波次，粉碎敌方防线。" },
  defend:     { id: "defend",     name: "核心守卫", short: "守卫", col: "#40e088", desc: "死守后方 3D「星核信标塔」，拦截偷家自爆车！" },
  capture:    { id: "capture",    name: "据点夺旗", short: "夺旗", col: "#00c6ff", desc: "驶入能量环占满 3 处据点，召唤轨道重炮清场！" },
  boss:       { id: "boss",       name: "战区首领", short: "首领", col: "#ff4d54", desc: "击破本战区巨型 3D 首领战车，领丰厚首通零件！" },
  endless:    { id: "endless",    name: "无尽星潮", short: "无尽", col: "#9c6bff", desc: "每波限时倒计时清场，每 10 波精选肉鸽芯片！" },
  daily:      { id: "daily",      name: "每日特勤", short: "特勤", col: "#ff6e48", desc: "每日随机特殊突变词条，首通赠 +180 零件与战令分！" },
};

const MISSION_MODES = [
  ["annihilate","annihilate","annihilate","defend","annihilate","boss"],
  ["annihilate","annihilate","defend","capture","annihilate","boss"],
  ["annihilate","annihilate","capture","defend","annihilate","boss"],
  ["annihilate","annihilate","capture","defend","annihilate","boss"],
  ["capture","capture","defend","capture","capture","boss"],
  ["annihilate","annihilate","defend","capture","annihilate","boss"],
];
const FIRST_CLEAR_BONUS = [300, 400, 500, 600, 700, 800];
const BOSSES = [
  { id: "pine_boss",  name: "林莽重炮手",   tag: "扇形重炮", hp: 310, speed: 30, r: 22, col: "#32c278", ability: "fan" },
  { id: "sand_boss",  name: "沙暴双炮车",   tag: "双联连射", hp: 380, speed: 33, r: 23, col: "#f5a623", ability: "twin" },
  { id: "tide_boss",  name: "怒涛迫击舰",   tag: "曲射炮击", hp: 440, speed: 27, r: 23, col: "#00b4e8", ability: "mortar" },
  { id: "frost_boss", name: "冰晶护盾巨坦", tag: "冰盾巨甲", hp: 500, speed: 25, r: 24, col: "#6cd4ff", ability: "shield" },
  { id: "mine_boss",  name: "钻机母车",     tag: "召唤自爆", hp: 560, speed: 24, r: 25, col: "#ff5c47", ability: "summon" },
  { id: "star_boss",  name: "星陨旗舰",     tag: "三阶终极", hp: 650, speed: 29, r: 25, col: "#a864ff", ability: "apex" },
];

const MAP_TERRAIN = [
  [[93,106,20,"pine"],[116,85,14,"pine"],[117,124,11,"rock"],[291,159,18,"rock"],[315,147,12,"rock"],[497,93,16,"pine"],[519,112,18,"pine"],[533,82,11,"pine"],[661,220,16,"crate"],[690,218,13,"crate"],[172,346,19,"pine"],[147,365,15,"pine"],[185,372,11,"rock"],[518,402,18,"rock"],[541,415,13,"rock"],[796,399,18,"pine"],[821,380,14,"pine"]],
  [[165,133,24,"rock"],[200,153,13,"rock"],[318,223,24,"crate"],[345,203,15,"crate"],[537,313,26,"crate"],[574,308,14,"crate"],[698,405,24,"pine"],[727,386,15,"pine"],[559,111,18,"rock"]],
  [[246,161,25,"pine"],[260,196,18,"pine"],[240,328,24,"pine"],[254,364,16,"pine"],[599,158,25,"rock"],[614,192,17,"rock"],[603,338,27,"rock"],[621,369,17,"rock"],[426,251,20,"crate"]],
  [[172,233,26,"crate"],[210,234,18,"crate"],[340,110,24,"rock"],[371,129,17,"rock"],[453,331,20,"pine"],[479,359,24,"pine"],[617,223,23,"crate"],[651,222,17,"crate"],[740,382,18,"rock"]],
  [[148,174,21,"pine"],[184,159,17,"pine"],[317,269,24,"rock"],[412,151,23,"crate"],[495,167,23,"crate"],[560,255,25,"rock"],[476,379,22,"crate"],[307,411,16,"rock"],[714,318,20,"pine"],[730,344,15,"pine"]],
  [[192,164,24,"rock"],[216,186,15,"rock"],[191,348,24,"crate"],[218,330,16,"crate"],[665,165,24,"crate"],[691,184,16,"crate"],[664,346,24,"rock"],[693,330,17,"rock"],[438,80,18,"pine"],[447,432,18,"pine"]],
];
const BARREL_SETS = [
  [[230,232],[455,272],[612,168],[602,344]],
  [[264,304],[438,186],[638,268],[468,388]],
  [[348,152],[516,246],[356,378],[728,212]],
  [[286,224],[524,154],[546,344],[720,256]],
  [[238,286],[458,252],[642,184],[622,372]],
  [[314,198],[578,198],[314,316],[578,316]],
];
const ZONE_SETS = [
  [{kind:"brush",x:212,y:156,r:44},{kind:"brush",x:436,y:172,r:46},{kind:"brush",x:336,y:424,r:44}],
  [{kind:"quicksand",x:232,y:384,r:54},{kind:"quicksand",x:468,y:208,r:54},{kind:"quicksand",x:698,y:176,r:50}],
  [{kind:"water",x:356,y:198,r:40},{kind:"water",x:524,y:322,r:42},{kind:"water",x:734,y:152,r:36}],
  [{kind:"ice",x:268,y:154,r:58},{kind:"ice",x:578,y:148,r:56},{kind:"ice",x:614,y:378,r:58}],
  [{kind:"gate",x1:352,y1:114,x2:352,y2:228,phase:0,thick:10},{kind:"gate",x1:588,y1:292,x2:588,y2:416,phase:3.75,thick:10}],
  [{kind:"meteor_zone",x:450,y:255,r:82}],
];
const CAPTURE_SPOTS = [
  [[450,255],[650,155],[290,390]],
  [[460,255],[250,150],[650,355]],
  [[450,255],[660,150],[260,390]],
  [[450,255],[660,145],[260,385]],
  [[450,255],[240,150],[665,360]],
  [[450,255],[265,155],[640,355]],
];
const PORTS = [[224,75],[635,91],[813,274],[65,240],[760,66],[850,466],[290,453]];
const CAMPAIGN_WAVES = [
  [["sss","sss"],["ssl","sls"],["lss","lss","ls"],["ssr","llr","sbr"],["slm","hsm","bsm"],["lls","bhm","Bs"]],
  [["sll","lss","ll"],["slst","bst"],["lhr","ssr","hlr"],["sbm","lht","lsrb"],["hsm","bbt","lslm"],["sslm","hbt","Blr"]],
  [["lls","hs","lhl"],["sst","bbm","hls"],["sbr","llm","hbts"],["lbbr","hlr","bsmr"],["ssbm","lbt","hbls","bbm"],["blsm","bht","llbr","Bt"]],
  [["slb","bll","hsb"],["lhlm","blt","shhs"],["blr","hsm","hbtr"],["sshr","hlm","lshr","bslr"],["hhsm","bbt","hhm","shbl"],["hlsm","bhht","bhsr","Bm"]],
  [["ssmr","hll","bht"],["sbbt","hlmr","bhbs"],["lhhm","bbsr","hlr","ssht"],["sshm","lbbr","lhbt","bssm"],["lbbr","hshm","blht","hbbr"],["hlbm","lbht","bbrs","Bmr"]],
  [["ssll","hbl","bh","Bs"],["lhbm","hbbt","sllm","lhhr"],["bbsr","hhlm","lbbr","hbhr"],["bslm","bhht","sbbm","lbhr"],["hhsm","blbt","ssbm","hhbr"],["ssbml","hbtr","hslbm","Bmt"]],
];
const MISSION_NAMES = [
  ["溪谷侦察","渡桥警戒","北岸搜索","松林守卫","封锁西岸","林莽会战"],
  ["驿道先遣","车辙追踪","北岗守卫","盐路夺旗","护卫车队","沙暴决战"],
  ["潮沟巡查","苇荡警戒","浅池夺旗","湿地守卫","逆潮追击","怒涛封锁"],
  ["隘口先锋","冰线穿插","山肩夺旗","雪坡守卫","岭脊增援","冰晶会战"],
  ["矿轨夺旗","货场争夺","北井守卫","道岔占领","矿坑夺旗","钻机决战"],
  ["迎击陨星","收复前哨","棱堡守卫","内环夺旗","拱卫星门","双星终战"],
];

const ENEMY_SPECS = {
  scout:  { hp: 44,  r: 11, speed: 54, col: "#e65b4c", dark: "#4b2220" },
  line:   { hp: 78,  r: 14, speed: 36, col: "#d9463e", dark: "#441c1d" },
  heavy:  { hp: 120, r: 17, speed: 23, col: "#8d3540", dark: "#2b1620" },
  burst:  { hp: 76,  r: 14, speed: 33, col: "#eb8328", dark: "#4a2a14" },
  medic:  { hp: 70,  r: 12, speed: 42, col: "#42d68a", dark: "#194430" },
  mortar: { hp: 76,  r: 13, speed: 26, col: "#e064a8", dark: "#421c36" },
  rusher: { hp: 42,  r: 11, speed: 82, col: "#ff3344", dark: "#4a1219" },
  boss:   { hp: 340, r: 23, speed: 29, col: "#a852ff", dark: "#281448" },
};
const KIND_MAP = { s: "scout", l: "line", h: "heavy", b: "burst", B: "boss", m: "medic", t: "mortar", r: "rusher" };

const ENDLESS_CHIPS = [
  { id: "ricochet", name: "弹射核心", arch: "弹道流", col: "#00c6ff", maxLv: 3, desc: "主炮撞墙或障碍物反弹 +1 次，伤害不衰减" },
  { id: "split3", name: "三联分裂", arch: "弹道流", col: "#00c6ff", maxLv: 3, desc: "主炮扇形分裂齐射（满级升级为 5 弹幕）" },
  { id: "pierce", name: "贯通穿甲", arch: "弹道流", col: "#00c6ff", maxLv: 3, desc: "主炮无视重甲并贯穿 +1 名敌军，伤害 +15%" },
  { id: "kill_shield", name: "噬能护盾", arch: "生存流", col: "#40e088", maxLv: 3, desc: "每次击破敌车回复 10-20% 护盾" },
  { id: "hit_nova", name: "反震力场", arch: "生存流", col: "#40e088", maxLv: 3, desc: "受击爆发 3D 震荡波击退并重创近敌" },
  { id: "magnet2x", name: "超导磁吸", arch: "生存流", col: "#40e088", maxLv: 3, desc: "零件掉落与磁吸收益 ×2~×3 并加速 OD 充能" },
  { id: "missile_salvo", name: "星隼齐射", arch: "专属强化", col: "#ffd026", maxLv: 3, desc: "全战车激活自动追踪星隼导弹齐射 +2~+4 枚" },
  { id: "mine_chain", name: "连锁雷暴", arch: "专属强化", col: "#ffd026", maxLv: 3, desc: "全战车移动自动布雷并触发连锁殉爆" },
  { id: "lava_pool", name: "熔岩焦土", arch: "专属强化", col: "#ffd026", maxLv: 3, desc: "火焰与击杀留下立体熔岩池持续灼烧敌军" },
];
const CHIP_INTERVAL = 10;

const DAILY_MUTATORS = [
  { id: "turbo", name: "全员极速", tag: "移速 ×2", col: "#00c6ff", desc: "敌我移速翻倍、炮弹提速 40%，上演高速立体对射！" },
  { id: "ricochet2", name: "弹球狂潮", tag: "反弹 ×2", col: "#ffd026", desc: "所有炮弹均可反弹 2 次，借掩体夹角打出神仙盲射！" },
  { id: "barrel_fest", name: "爆破油库", tag: "满地油桶", col: "#ff4d54", desc: "战场额外空投 12 只高爆红油桶，一枪连环清屏！" },
  { id: "glass_cannon", name: "一击必杀", tag: "高伤脆甲", col: "#ff6e48", desc: "敌我伤害 ×2.5、护甲减半，谁先开火谁主宰沙盘！" },
  { id: "overcharge", name: "无限超载", tag: "大招 ×3", col: "#9c6bff", desc: "OD 战术大招充能速度 ×3，全程大招轰炸停不下来！" },
  { id: "swarm_rush", name: "自爆狂潮", tag: "工兵突袭", col: "#ff4d54", desc: "大量自爆突击车冲锋，远程点爆反杀整支敌军编队！" },
  { id: "frost_drift", name: "极寒漂移", tag: "全图冰面", col: "#84deff", desc: "战区全境覆冰，全体战车高速惯性漂移甩尾对决！" },
  { id: "supply_rain", name: "空投狂欢", tag: "补给 ×3", col: "#40e088", desc: "战术空投箱高频投放且零件掉落翻倍，爽刷全场！" },
];

const SEASON_TIERS = [
  { name: "整装启程", goal: 30, reward: 40 },
  { name: "前线补给", goal: 70, reward: 60 },
  { name: "装甲整备", goal: 120, reward: 80 },
  { name: "战术晶片", goal: 180, reward: 100 },
  { name: "先遣勋章", goal: 260, reward: 120 },
  { name: "突击物资", goal: 360, reward: 150 },
  { name: "重装军需", goal: 480, reward: 180 },
  { name: "星轨金库", goal: 620, reward: 220 },
  { name: "精英赏金", goal: 780, reward: 260 },
  { name: "指挥官礼箱", goal: 960, reward: 320 },
  { name: "王牌军需", goal: 1160, reward: 400 },
  { name: "星陨鎏金", goal: 1400, reward: 500, skin: "starfall_gold", skinName: "星陨鎏金涂装" },
];

const TRACKS = [
  { id: "bgm_lobby", name: "逐星整备曲", tag: "主大厅" },
  { id: "bgm_pine", name: "松溪晨行", tag: "01 松溪" },
  { id: "bgm_amber", name: "赤砂奔袭", tag: "02 赤砂" },
  { id: "bgm_mist", name: "雾湾潜行", tag: "03 雾湾" },
  { id: "bgm_frost", name: "霜岭疾驰", tag: "04 霜岭" },
  { id: "bgm_battle", name: "铁履冲锋曲", tag: "05 暮矿" },
  { id: "bgm_starfall", name: "星陨终战", tag: "06 星陨" },
];

const CHANGELOG = [
  {
    version: "V3.2", date: "2026-12", title: "横屏顶部安全区全面下移防遮挡 & 双端交互升级",
    items: [
      "顶部导航栏、战斗血条/倒计时与暂停按钮整体下移 68px，彻底避开 B站 Toy 横屏顶部悬浮按钮与胶囊菜单，零遮挡点击更顺手。",
      "同步优化 6 大分页卡片垂直节奏（战车工坊、商城、战役图鉴、月度战令、战书与设置），确保 16:9 横屏与移动端完整展示无裁切。",
    ],
  },
  {
    version: "V3.1", date: "2026-12", title: "手绘厚涂设定 × Blender 精雕 3D 模型全面焕新",
    items: [
      "5 款玩家战车、敌军重坦与关底 Boss 全面换装 Blender 精雕多部件 GLB 3D 模型（含负重轮、铆钉斜甲、独立旋转炮塔与自发光核心）。",
      "6 大战区沙盘铺装高清手绘俯视地形贴图（道路、木桥、溪流、冰川裂纹），叠加 2048 实时 PCF 软阴影与手绘描边轮廓。",
      "高爆油桶、战术木箱、立体多层松树与棱面岩块全数 3D 精雕换新。",
    ],
  },
  {
    version: "V3.0", date: "2026-12", title: "OP Nova 星启 3D 微缩战棋重构（B站 Toy 版）",
    items: [
      "全新 WebGL2 3D 微缩战场，完整承袭 36 关 4 大战术模式、6 大巨型首领、无尽星潮与 12 档鎏金战令。",
      "专为 B站 Toy 零广告爽玩优化：纯离线单包、7 首原声电台、PC 键鼠 + 手机触屏与 #SF3 评论区战书约战。",
    ],
  },
];

const PRESET_CHALLENGES = [
  { label: "喷火试驾约战 · 免费开 FT-06", sub: "赤砂护送 01 关 · 48 秒清场", campaign: 2, mission: 1, tank: "flame", targetTime: 48, targetCombo: 4, seed: 0x3F8C, preset: true },
  { label: "磁轨狙击试驾 · 免费开 RG-04", sub: "霜岭突围 01 关 · 52 秒清场", campaign: 4, mission: 1, tank: "rail", targetTime: 52, targetCombo: 4, seed: 0x7D4A, preset: true },
  { label: "蜂群母车试驾 · 免费开 DR-12", sub: "暮矿夺旗 01 关 · 56 秒清场", campaign: 5, mission: 1, tank: "drone", targetTime: 56, targetCombo: 4, seed: 0x9C4E, preset: true },
];
