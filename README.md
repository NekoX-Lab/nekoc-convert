# nekoc-convert

编程猫 Kitten 4（`.bcm`）与 Kitten N（`.bcmkn`）作品互转工具 `kconv`，建立在 [NekoC](https://github.com/NekoX-Lab/NekoC) 的内部标准表示和运行时之上。

## 用法

```bash
cargo build --release
```

```bash
target/release/kconv check 作品.bcm
```

```bash
target/release/kconv to-n 作品.bcm -o 作品.bcmkn --verify-frames 600
```

```bash
target/release/kconv to-4 作品.bcmkn -o 作品.bcm --verify-frames 600
```

```bash
target/release/kconv verify 原作.bcm 转换后.bcmkn --frames 600 --seed 1
```

- `to-n`：遇到 Kitten N 里没有对应积木的 Kitten 4 积木会报错退出，并列出这些积木，不会悄悄丢掉。
- `verify`：两个作品各按自己格式的语义在 NekoC 运行时里运行（虚拟时钟、固定随机种子），逐帧对比场景、变量、列表和角色状态，报告第一处不一致。
- 批量统计：`node tools/corpus.mjs <样例目录> [帧数]`，结果写到 `target/corpus-report.json`。

## 行为一致的含义

`verify` 只证明在 NekoC 对两个官方运行时的模拟下行为一致，不能代替官方播放器实测。转换出的 `.bcmkn` 交付前还应该用 NekoC 的 `tools/editor-compat.mjs` 检查官方编辑器能否加载。

## 现状（NekoC 自带的 552 个 Kitten 4 样例，各跑 300 帧）

| 环节 | 一致 | 不一致 | 失败 |
|---|---|---|---|
| Kitten 4 → Kitten N | 150 | 83 | 319（含 Kitten N 没有的积木） |
| 再转回 Kitten 4，与原作对比 | 52 | 7 | 174（导出不支持的 Kitten N 积木） |

抽查的转换结果（特效、调度、图层样例）都通过了官方编辑器加载检查。图层“最上层”在 Kitten N 编辑器里的取值是 `peak`，写成 `top` 会被编辑器改成 `?`，这是靠编辑器检查发现的，所以新映射都要抽样跑编辑器检查。

已映射：NekoC 运行前改写能直接得到的 Kitten N 积木；场景切换效果；设置/增加特效（作用域 0–6）；获取角色属性和克隆体属性（坐标、宽高、造型序号、特效）；移到最上/最下/上一层/下一层；显示/隐藏自己。

故意不映射（两边规则不同，映射了行为会变）：方向属性（Kitten 4 归一到 ±180°）、亮度属性（Kitten 4 加了 100）、渐显渐隐（时序不同）、显示/隐藏其他角色（Kitten N 只能用“告诉”，晚一帧生效）。

这些样例大多是专门测试某一个积木的，所以失败比例偏高，不代表普通作品的情况。

## 待办

1. 继续补 Kitten 4 → Kitten N 的映射：旧版按 id 切造型（`kitten4_legacy_costume`）、在指定位置克隆（`kitten4_split`）、云变量、屏幕抖动、文本下标。其中屏幕抖动和文本下标 Kitten N 没有对应积木，要用积木组合模拟。Kitten N 没有物理积木，物理作品只能报错。
2. 消除转换后的语义差异：计时器精度、同一帧内脚本的执行顺序、场景里的画笔积木、列表越界取值。
3. Kitten N → Kitten 4：NekoC 的导出只认它内置对照表里的 Kitten N 积木（场景切换效果、克隆属性、对话框、图章等都会报错），这张表在 NekoC 的 `src/kitten4.rs` 里，kconv 绕不过去，要给 NekoC 提 PR 补反向映射；另外还有自制积木展开、局部变量改成全局变量、`for` 循环改写，Kitten 4 不支持的积木明确报错。
4. 把官方播放器实测接进校验流程。
