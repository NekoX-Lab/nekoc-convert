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
| Kitten 4 → Kitten N | 31 | 25 | 496（含不透明积木） |
| 再转回 Kitten 4，与原作对比 | 48 | 7 | 1 |

这些样例大多是专门测试某一个积木的，所以失败比例偏高，不代表普通作品的情况。

## 待办

1. 补齐不透明积木到 Kitten N 的映射，按出现次数排：特效（`self_set_effect_2`、`self_clear_effects`、`self_change_effect_3`）、场景切换（`set_scene_transition`、`switch_to_screen`）、物理（`physics2_*`、`set_gravity`、`set_velocity`）、造型（`set_costume_by_id`）、镜像克隆（`mirror`、`start_as_a_mirror`、`get_clone_index_property`）。Kitten N 没有的积木改用等价的积木组合实现，实在没有的明确报错。
2. 消除转换后的语义差异：计时器精度、同一帧内脚本的执行顺序、场景里的画笔积木、列表越界取值。
3. Kitten N → Kitten 4：自制积木展开、局部变量改成全局变量、`for` 循环改写，Kitten 4 不支持的积木明确报错。
4. 把官方播放器实测接进校验流程。
