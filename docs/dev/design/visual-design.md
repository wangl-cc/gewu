# Gewu 视觉设计规范

本文档确立 Gewu 的视觉定位、排版间距与层级参数、固定语义颜色 Token 体系、控件状态矩阵、可选高对比度模式与非颜色提示规则，以及表格、查找、图表和浮层的专属细则。依据：[产品界面规格](../../spec/interface.md)、[查找与筛选规格](../../spec/search-and-filter.md) 与 [theme.rs](../../../crates/gewu-gpui/src/theme.rs)。

文档定位与范围说明：`docs/spec/` 只描述用户可见的功能与交互行为；本规范涵盖色值、Token、几何与控件状态等实现级约束，与产品交互规格配套使用。范围筛选上界显示方式（是否改开区间）与缺失值默认策略归属 [search-and-filter.md](../../spec/search-and-filter.md)，不在本规范内决定。

---

## 一、视觉定位与可检查标准

Gewu 不过分追求模仿系统原生控件的外观细节，但绝不能像十年前、二十年前的老旧桌面软件，也不能像网页端后台；整体精致度对标 **Zed、Linear、TablePlus**。具体以三条可检查标准为准：

- **不像老软件**：不用渐变、斜面、内阴影、粗黑边框；区域分隔使用半透明细线；高饱和色彩仅出现在强调色、查找高亮和图表数据上，其余保持克制的中性灰阶；同一种控件全应用只有唯一一套实现，尺寸、圆角、间距严格统一。
- **不像网页**：不用亮色底配黑字的按钮，不用大内边距、胶囊按钮堆叠、大圆角松散卡片；保持紧凑的桌面信息密度（标准控件高 `26–28pt`，正文 `13pt`）；键盘操作、焦点环、右键菜单完整，不依赖仅悬停才出现的操作。
- **精美**：空间层级只靠字号字重（约三级）、灰阶前景（正文 / 次要 / 禁用）与表面高度（`canvas` / `surface` / `elevated`）建立，不靠花哨颜色和重边框；细线对齐物理像素（`1 / scale_factor`）；浮层拥有清晰的空间分离（`elevated` 表面 + 细边 + 柔和投影）；查找高亮与选区不压过数据阅读本身。

---

## 二、排版、间距、圆角、层级投影与基础动效

### 2.1 字体与字号字重

- **正文字级（`13pt` Regular，`text_body`）**：表格单元格、标题栏文件名、普通按钮、分段控件、输入框、下拉框、菜单项与快捷键、提示条与标签正文（表格数值、行号与界面计数统一启用 `tnum` 等宽数字）。
- **结构标题级（`13pt` Semibold）**：检查器小节标题与模态弹窗标题，靠字重与正文区分；表头列名为 `12pt` Medium，见 6.1。
- **空状态标题（`15pt` Semibold，`text_empty_title`）**：整窗只显示一条说明时的标题，如打不开文件。
- **辅助次级（`11pt` Regular，`text_secondary`）**：工具提示、`22pt` 小按钮（Medium）、计数、展开项、行号、坐标轴刻度、副标题与条件说明；表头列类型为 `10.5pt`（刻度与计数启用 `tnum`）。
- **专有文本字体**：单元格纯值预览浮层沿用表格单元格同款字体（`13pt` + `tnum`，`null` 保持斜体弱化）；错误页 `Technical details` 诊断框使用 `11pt` 等宽字体。

### 2.2 间距、控件高度与圆角标尺

- **间距标尺**：全应用严格只使用 **`4 / 8 / 12 / 16 / 24pt`**（面板内边距与卡片间距以 `12pt`、`16pt` 为主，行内控件间距用 `4pt`、`8pt`）。
- **表格行高**：支持 `24 / 28 / 32pt` 三档，与 [interface.md](../../spec/interface.md) 一致。
- **标准控件高度**：主/次/危险按钮、单行输入框、下拉选择器与分段控件统一 **`28pt`**（小弹层与编辑弹层用 `24pt`，其按钮 `22pt`，见 6.4），同一水平排内的控件必须严格上下齐平（同步修复标题栏 `Find in table` 框比侧栏按钮矮、排序行 `Asc | Desc` 比下拉框矮、范围筛选 `Minimum` / `Maximum` 输入框偏胖的问题）。图标按钮统一 **`22×22pt`**；列表行高 **`24pt`**；右键菜单与下拉菜单项沿用控件库的 **`26pt`**。
- **圆角**：常规按钮、输入框、下拉框、分段外槽为 **`6pt`**；分段选中滑块为 **`4pt`**；紧凑图标按钮与 `22pt` 按钮为 **`5pt`**；浮层、菜单与模态弹窗为 **`10pt`**，工具提示为 **`6pt`**；开关胶囊与占比条使用 **`rounded_full`**。

### 2.3 层级高度与投影参数（阴影仅用于浮层）

- **浅色模式 `elevated` 浮层**：表面为 `#FFFFFF`，边框 `1px` `elevated_border`，配双层柔和投影：`offset(0, 4) blur 16 #000000@12%` 叠加 `offset(0, 1) blur 3 #000000@6%`。
- **暗色模式 `elevated` 浮层**：主要依靠表面明度逐级抬升（`elevated #2C2C2E` > `surface #252527` > `canvas #1E1E1E`）与顶部/外缘细微高光 `elevated_border`（`#FFFFFF@13%`）建立立体感，辅以克制的深色环境投影 `offset(0, 6) blur 20 #000000@36%`。
- **模态遮罩（`backdrop`）**：亮色 `#000000@24%`，暗色 `#000000@46%`。非浮层控件（主表、侧栏、分段滑块微调之外的区域）不使用大投影。

### 2.4 焦点、滚动条、图标与动效

- **焦点**：只在窗口激活时显示，统一 `2px` `focus_ring`。有边框的控件（输入框、下拉框、查找框）把自己的边框换成边缘以内的粗线，控件大小与文字位置不变；其他控件只在键盘操作时，在边缘上骑一圈镂空环（里外各 `1px`），不加底色、不留空隙。列表行（弹层里的复选框行、整行选择器）与分段控件的环整圈画在边缘以内，聚焦时与旁边的输入框一样大。没有内边距的控件，环画在外侧并离内容 `2px`：展开项与检查器小节标题四边都留，复选框的文字行上下本来有空，只留左右。`accent` 填充的控件用半透明的 `accent_ring` 画在外侧。会裁切内容的父容器要给伸到边缘外的环留出位置。
- **滚动条**：主表跟随系统的显示偏好。自动隐藏时，滚动条在滚动期间短暂覆盖内容。常显时，只在内容溢出的方向预留轨道，底行和最右列均可完整读到。
- **图标**：单色线性风格，`14–16pt`，统一使用 `foreground` 或 `muted_foreground`。
- **动效**：仅在弹层显隐与检查器侧栏展开/收起时使用 `100–150ms` 短促缓动（尊重系统“减少动态效果”设置）；表格滚动、单元格选区移动与查找结果跳转保持零动画即时响应。

---

## 三、语义颜色 Token 与 `Default` 默认主题色表

- **强调色由主题固定，不跟随系统**：默认主题命名为 **`Default`**；移除 [platform.rs](../../../crates/gewu-gpui/src/platform.rs) 中读取 `NSColor::controlAccentColor()` 的逻辑，`document_colors` 不再接收外部强调色参数，强调色固定为亮色 `#007AFF`、暗色 `#0A84FF`。
- **前景色按角色成对写死，不在运行时计算**：每组实心填充色与其前景成对声明（`accent` / `accent_foreground`、`danger_fill` / `danger_fill_foreground`），组件只读取不计算；彻底移除 [theme.rs](../../../crates/gewu-gpui/src/theme.rs) 中的 `contrasting_ink`。`Default` 主题中强调色与危险色的实心填充上一律使用纯白字、纯白勾；淡色叠底（选区、查找命中）和中性控件一律使用 `foreground`。
- **不以对比度数值作为默认主题目标**：下表颜色基于 AppKit 语义色与桌面工具经验选定作为参考起点，最终以亮/暗实拍截图肉眼校准为准；全部颜色字面量仅允许出现在 [theme.rs](../../../crates/gewu-gpui/src/theme.rs)（与主题单测）内。

颜色分三层，组件只读第三层，自己不混色、不改透明度：

1. **基础色**：每套主题各自选定约十个颜色（[default.rs](../../../crates/gewu-gpui/src/theme/palettes/default.rs)、[catppuccin.rs](../../../crates/gewu-gpui/src/theme/palettes/catppuccin.rs)）。
2. **衍生规则**：编译期由基础色混色或加透明度得出（[neutral.rs](../../../crates/gewu-gpui/src/theme/palettes/neutral.rs)）。高对比模式与 `Default` 同一套规则，只用更强的档位；规则得不出的值由单套主题覆盖，并写明原因。
3. **语义 Token**：`GewuPalette` 的字段。注为“叠加”的是半透明色，叠在下层之上；其余是最终色。

下表为 `Default` 的取值：

| 分组 | Token 名称 | `Default Light` | `Default Dark` | 参考依据与层级说明 |
| :--- | :--- | :--- | :--- | :--- |
| 表面层级 | `canvas` | `#FFFFFF` | `#1E1E1E` | 对齐 `windowBackgroundColor`，主表与窗口底色 |
| 表面层级 | `stripe` | `#000000@3.5%` | `#FFFFFF@4%` | 参考 `alternatingContentBackgroundColors[1]` 微调，铺满表体行宽 |
| 表面层级 | `surface` | `#F6F6F6` | `#252527` | 表头、左侧行号槽、检查器与状态栏，略区分于 `canvas` |
| 表面层级 | `elevated` | `#FFFFFF` | `#2C2C2E` | 菜单、Tooltip、筛选浮层与模态弹窗，暗色明确高于 `surface` |
| 表面层级 | `backdrop` | `#000000@24%` | `#000000@46%` | 模态对话框背景压暗遮罩 |
| 边线网格 | `border` | `#000000@11%` | `#FFFFFF@12%` | 对齐 `separatorColor`，面板分割线与控件常规边框 |
| 边线网格 | `border_hover` | `#000000@20%` | `#FFFFFF@22%` | 叠加：输入框悬停边框 |
| 边线网格 | `grid` | `#000000@7%` | `#FFFFFF@7%` | 叠加：数据表列分割线与图表网格线，弱于面板 `border` |
| 边线网格 | `elevated_border` | `#000000@12%` | `#FFFFFF@13%` | 浮层与弹窗细边框（暗色提供边缘微弱高光） |
| 文字前景 | `foreground` | `#262626` | `#E5E5E7` | 对齐 `labelColor`，正文、单元格数值、按钮主文字 |
| 文字前景 | `muted_foreground` | `#68686D` | `#98989D` | 对齐 `secondaryLabelColor`，列类型、行号、斜体 `null`、说明标签 |
| 通用控件 | `segment_track` | `#000000@6%` | `#000000@28%` | 分段控件凹槽底色（浅色配极淡 `border` 轮廓避免悬浮感） |
| 通用控件 | `raised` | `#FFFFFF` | `#FFFFFF@16%` | 分段控件选中滑块（暗色参考 `controlColor`，严格亮于 `segment_track`） |
| 通用控件 | `knob` | `#FFFFFF` | 由 `elevated` 混 16% 白 | 可拖动把手的不透明填充，被盖住的内容不透出；高对比深色混 8%，与未选中的灰柱拉开 |
| 通用控件 | `fill` | `#000000@6%` | `#FFFFFF@11%` | 叠加：次级按钮与选中的列头、行号（不随窗口失焦变浅） |
| 通用控件 | `fill_hover` | `#000000@10%` | `#FFFFFF@16%` | 叠加：控件、列表行与列头的悬停底色 |
| 通用控件 | `fill_pressed` | `#000000@14%` | `#FFFFFF@20%` | 叠加：控件按下底色 |
| 通用控件 | `menu_pressed` | 由 `elevated` 混 `fill_pressed` | 同左 | 菜单项按下的不透明底色（组件库已在父行绘制悬停） |
| 通用控件 | `scrollbar` | `muted_foreground@55%` | 同左 | 叠加：滚动条滑块 |
| 通用控件 | `scrollbar_active` | `muted_foreground@80%` | 同左 | 叠加：拖动中的滚动条滑块 |
| 强调状态 | `accent` | `#007AFF` | `#0A84FF` | 主题固定强调色，用于主按钮与复选框的填充 |
| 强调状态 | `accent_foreground` | `#FFFFFF` | `#FFFFFF` | 成对写死的纯白文字与纯白复选框对勾 |
| 强调状态 | `accent_hover` | `#006CE6` | `#2693FF` | 实心强调色按钮不透明悬停底色 |
| 强调状态 | `accent_pressed` | 由 `accent` 混 12% 黑 | 同左 | 实心强调色按钮按下底色 |
| 强调状态 | `accent_ink` | `#007AFF` | `#0A84FF` | 强调色的线条、图标与标记（漏斗、插入线、边线）；`accent` 只作填充 |
| 强调状态 | `selection_active` | `#007AFF@16%` | `#0A84FF@22%` | 激活窗口选区底色，同步映射对应表头与行号栏高亮 |
| 强调状态 | `selection_inactive` | `#DCDCDC@55%` | `#FFFFFF@10%` | 对齐 `unemphasizedSelectedContentBackgroundColor`，窗口失焦中性选区 |
| 强调状态 | `focus_ring` | `#007AFF` | `#0A84FF` | 键盘焦点环与当前单元格内框（失焦退化为 `border` 加深中性灰） |
| 强调状态 | `accent_ring` | `#007AFF@50%` | `#0A84FF@50%` | 叠加：`accent` 填充外侧的焦点环，与填充区分（高对比深色的 `focus_ring` 本就不同，用不透明） |
| 强调状态 | `find_span` | `#E5B84B@28%` | `#E5B84B@26%` | 单层查找命中子串暖琥珀底色（具体浓度以 `03`/`31b` 实拍为准） |
| 强调状态 | `find_span_current` | `#E5B84B@48%` | `#E5B84B@44%` | 当前查找命中子串，明确深于普通命中一级 |
| 强调状态 | `find_current_border` | `#C48F00@78%` | `#F0C24B@78%` | 当前查找命中单元格的 `1.5px` 内描边 |
| 强调状态 | `danger_text` | `#C92A2A` | `#FF6961` | 报错与警示提示文字 |
| 强调状态 | `danger_fill` | `#D9383A` | `#D9383A` | 实心危险确认按钮（`Hide`）底色，与 `danger_text` 分离 |
| 强调状态 | `danger_fill_foreground` | `#FFFFFF` | `#FFFFFF` | 实心危险按钮成对写死的纯白文字 |
| 图表数据 | `chart_primary` | `#007AFF@75%` | `#0A84FF@82%` | 直方图选中柱、散点与 `Common values` 占比条 |
| 图表数据 | `chart_primary_hover` | `#007AFF` | `#0A84FF` | 图表柱与散点悬停/高光色 |
| 图表数据 | `chart_muted` | `#000000@20%` | `#FFFFFF@22%` | 范围筛选直方图未选中柱子的中性灰 |
| 图表数据 | `brush_fill` | `#007AFF@14%` | `#0A84FF@18%` | 范围直方图刷选区间底色（配合两侧 `accent_ink` 边线） |
| 图表数据 | `bar_track` | `#000000@7%` | `#FFFFFF@10%` | `Common values` 100% 宽度圆角底轨 |

框架兼容说明：在 [theme.rs](../../../crates/gewu-gpui/src/theme.rs) 中将核心通用字段同步映射到 `gpui_kit::base::ColorTokens`（`background`、`surface`、`foreground`、`muted_foreground`、`border`、`primary`、`primary_foreground`、`secondary`、`destructive`、`ring`、`selection`），供内置基础组件消费；完整 34 项 `GewuPalette` 作为全局扩展供 Gewu 表格与面板直接读取。

---

## 四、控件状态表

全应用所有禁用态控件统一附加 **`disabled_opacity = 0.45`** 与 `cursor_default`，且禁用时不响应悬停或按下变化；同一类控件全应用共用唯一组件实现：

| 控件类型 | 默认 | 悬停 | 按下 | 禁用 | 焦点 | 窗口失焦 |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| 主按钮 | `accent` 底 + `accent_foreground` 白字 | `accent_hover`（不透明） | `accent` 微压暗（不透明） | `opacity(0.45)` + 无 hover | 外侧 `accent_ring` 环 | 底色不变或按原生略弱化、文字保持可读 |
| 次级按钮 | `fill` 底 + `foreground` 字（全应用唯一样式，统一替换白底描边按钮） | `fill_hover` | 底色再深一阶（`+4%` alpha） | `opacity(0.45)` + 无 hover | 边缘上 `focus_ring` 环 | 保持中性外观 |
| 危险按钮 | `danger_fill` 底 + `danger_fill_foreground` 白字 | 不透明略压暗 `#C32E30` | 再压暗 `#AD2628` | `opacity(0.45)` + 无 hover | 边缘上 `focus_ring` 环 | 保持可读 |
| 分段控件（全应用 5 处共用唯一组件） | 槽 `segment_track` + 选块 `raised` + `foreground` 字 | 未选项底轻叠 `fill_hover` | 未选项微沉降反馈 | `opacity(0.45)` | 外槽边缘以内 `focus_ring` 环 | 保持中性层次，不随强调色变化 |
| 复选框 | 未选 `canvas` 底 + `muted_foreground` 框；已选 `accent` 底 + `accent_foreground` 白勾 | 框边略加深 / `accent_hover` | 轻微缩小或底色略压暗 | `opacity(0.45)` | 独立复选框：整行外侧 `focus_ring` 环；列表中的复选框行：行边缘以内 `focus_ring` 环 | 已选可保持柔和中性或中性灰边 |
| 输入框 / 下拉框（`28pt` 齐平） | `canvas` 或 `surface` 底 + `1px` `border` + `foreground`（占位符 `muted_foreground`） | 边框略加深至 `#000000@20%` / `#FFFFFF@22%` | 下拉触发保持悬停加深 | `opacity(0.45)` | 边框变为 `2px` `focus_ring` | 焦点框消退或退回 `border` |
| 右键 / 下拉菜单项（`elevated` 容器，行高 `26pt`） | 透明底 + `foreground` 字（快捷键 `muted_foreground`） | `fill_hover` 圆角高亮条 | 底色微加深 | `muted_foreground` + `opacity(0.45)` | 键盘高亮同悬停条 | 菜单关闭 |

---

## 五、高对比度模式与不只靠颜色区分（色盲友好）

### 5.1 高对比度模式（可选，非默认）

- **三档设置**：Preferences 中提供高对比度开关三档——**`跟随系统（默认）/ 关 / 开`**；当设为“跟随系统”时，在 [platform.rs](../../../crates/gewu-gpui/src/platform.rs) 读取 macOS 系统的“提高对比度”（`NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast`）状态。
- **实现架构**：高对比度模式是**同一套 `GewuPalette` Token 的另一组独立取值表**，组件渲染代码内部不写 `if high_contrast` 分支。开启后在色表中同步加深：`border`、`grid`、`elevated_border`、`muted_foreground`、`find_current_border`，并适当压深 `accent` 与 `danger_fill`。
- **对比度测试归属**：`>= 4.5 : 1` 的 WCAG 对比度自动化断言**只针对高对比度模式运行**。

### 5.2 不只靠颜色区分（色盲友好，默认外观即生效）

即使在普通默认模式下，所有关键状态也必须具备非颜色视觉线索：

- **查找当前命中**：除子串底色外，额外绘制 `1.5px` `find_current_border` 内描边，不单靠背景区分。
- **表格当前单元格**：带清晰的 `1.5–2px` 单元格内描边，选区边缘清晰。
- **错误与警示**：报错提示和警示文案旁附带状态图标，不只靠 `danger_text` 红色字传达错误。
- **图表刷选与选中**：直方图刷选范围除 `brush_fill` 与 `chart_primary` 对 `chart_muted` 的区别外，在选区左右各加一条通高的 `accent_ink` 边线，上下不加边界。
- **系统增强**：当 macOS 开启“区分时不只用颜色”（`accessibilityDisplayShouldDifferentiateWithoutColor`）或高对比度模式时，进一步加粗当前选中框、为直方图非选柱/刷选区补充纹理或更明确的边框区分。

---

## 六、表格、查找、图表与浮层专属细则

### 6.1 表格专属规范

- **表头两行**：列名 `12pt` Medium（`foreground`），数据类型 `10.5pt` Regular（`muted_foreground`）。
- **排序与筛选图标**：表头标记统一为图标库图标，`12pt`。排序方向用箭头（`arrow-up` / `arrow-down`），与多列优先级数字常态可见（`muted_foreground`）；未激活筛选的列在悬停或列选中时显现线条漏斗（`muted_foreground`），已应用筛选的列常驻实心漏斗（`accent`），不单靠颜色区分。状态栏用同一个实心漏斗，排序用 `arrow-up-down`；排序弹层的方向按钮与表头同款。
- **选区与联动**：当前活动单元格绘制内描边；选区覆盖的所有行号格与列头同步叠加选中高亮；表格保留 `stripe` 斑马纹（铺满表体行宽）与 `surface` 左侧行号栏。
- **空值与列宽手柄**：`null` 使用 `muted_foreground` 斜体；列宽拖拽手柄悬停时显示清晰细线标识；窗口失焦时选区与当前单元格框全部退化为 `selection_inactive` 与中性灰框。

### 6.2 查找高亮（单层设计 + 截断兜底 + 绘制层级）

- **单层高亮规则**：仅对命中的文本子串铺 `find_span` 底色；**单元格整体不再铺底色，也不绘制底部通栏横线**。当前命中单元格将其子串加深一级为 `find_span_current`，并在单元格四周绘制 `1.5px` `find_current_border` 内框（文本维持原有 `foreground`，不另配刺眼高对比字色）。
- **窄列截断兜底**：当某命中单元格的匹配子串全部落在列宽截断 `…` 之后（[find_style.rs](../../../crates/gewu-gpui/src/table/find_style.rs) 可见区内无匹配切片）时，自动给末尾的 `…` 铺 `find_span`（当前命中时 `find_span_current`），避免截断命中在界面上静默隐身。
- **重叠绘制层级（从底到顶）**：`选区底（selection）` → `命中子串（find_span / find_span_current）` → `当前命中框（find_current_border）` → `当前单元格框（focus_ring）`。
- **验收标准**：200 万行大表快速滚动时命中清晰可读；`31b` 整列全命中时清爽透气，不糊成一整条黄色色带；多命中同屏时能一眼分辨当前命中项。

### 6.3 图表与侧栏分布条

- **范围筛选直方图**：未选中柱用 `chart_muted`，选中区间内柱用 `chart_primary`，区间背景铺满绘图高度的 `brush_fill`，两侧为通高 `accent_ink` 边线，不加图框；边线中间压 `7×22pt` 胶囊把手：`knob` 不透明填充、`1pt` 细边、一道 `muted_foreground` 中线，悬停与拖动只加粗边线、加深投影；直方图柱间距统一 `1px`。
- **散点图与坐标轴**：散点使用 `chart_primary`（悬停 `chart_primary_hover`），选中点绘制高辨识度外描边环；坐标轴网格用 `grid`，刻度标签统一 `11pt`、`muted_foreground`、`tnum`。
- **侧栏 `Common values`**：占比蓝条（`chart_primary`）包裹在 100% 宽度的 `bar_track` 胶囊轨道中，一眼可对照所占比例。

### 6.4 浮层、菜单与对话框收口

- **极简单元格纯值预览浮层（原 `Cell details`）**：去掉 `"Cell details"` 粗标题以及 `Remarks` 等冗余列名（单元格已在原位高亮指示），弹开直接展示完整单元格值本身；**字体与表格单元格完全一致**（`13pt` + `tnum`，`null` 斜体弱化）；宽高紧贴内容紧凑自适应（短值不撑出大块留白，长值在最大宽高限制内滚动）；只提供轻巧的 `Copy` 操作，按 `Esc` 或点击外部即关闭。
- **错误页 `Technical details`**：放入 `12pt` 内边距、`6pt` 圆角的统一浅底（`surface`）细边（`border`）可滚动诊断框中，正文使用 `11pt` 等宽字体。
- **暗色右键菜单（修复 `dark/18`）**：上下文菜单容器统一采用 `elevated` + `elevated_border` + 柔和投影，菜单项行高 `26pt`。
- **次级按钮全应用唯一化（修复 `19b`）**：全应用的次级按钮统一使用标准 `fill`，取消白底细边异形按钮。
- **`Visible columns` 对话框（`19b`–`19d`）**：搜索框下直接是列表，不加外框；列表顶部一个三态 `All Columns` 复选框（搜索时为 `All Matching`，只作用于匹配项），与各行复选框对齐；行首是拖动把手，类型右对齐，不放上下移动按钮，改用拖动、右键菜单与 `⌥↑` / `⌥↓` 排序；`Restore Default Order` 是左对齐的无底色文字按钮，`Done` 是唯一的主按钮。隐藏确认只用文字说明，不加警告图标。
- **状态栏条件摘要（`16b`、`41`、`42`）**：触发器平时无底色，文字 `11pt` `muted_foreground`，前置表头同款漏斗或排序图标；悬停与展开时才有底色。
- **编辑弹层（列筛选，`10`、`10b`、`11`、`14`）**：先编辑再应用，宽 `300pt`，无可见标题；分段控件、输入框与列表行高 `24pt`，底部按钮 `22pt`，`Apply` 是唯一的强调色按钮，`Reset` 与 `Cancel` 无底色；已应用的条件说明为 `11pt` `muted_foreground`。
- **三级容器**：小弹层用 `list_popover`（成行的列表）或 `content_popover`（几个控件或一个值），编辑弹层用 `edit_popover`，模态对话框用 `dialog`（`13pt` Semibold 标题、至多一个主按钮），都在 `ui::container`。
- **小弹层**：点一下就生效的弹层（筛选摘要、排序摘要）没有标题和 `Done`，宽度随内容取 `240–320pt`，行高 `24pt`，正文 `13pt`、说明 `11pt`；操作为整行文字或 `22pt` 图标按钮，仅悬停时有底色。
- **`File Info` 顺手微调（低优先级，不强求）**：按 `12–16pt` 间距标尺适当收紧 [shell/info.rs](../../../crates/gewu-gpui/src/shell/info.rs) 标签列与数值列之间的宽空白。

---

## 七、自动化检查与验收清单

- **源码颜色字面量静态检查**：执行 `grep` 确认除 [theme.rs](../../../crates/gewu-gpui/src/theme.rs)（与 [theme_tests.rs](../../../crates/gewu-gpui/src/theme_tests.rs)）外，整个 `crates/gewu-gpui/src/` 不存在任何硬编码颜色值（`rgb(`、`rgba(`、`hsla(`、`white()`、`black()`、`0x...`）。
- **主题单测重写（[theme_tests.rs](../../../crates/gewu-gpui/src/theme_tests.rs)）**：
  - `Default` 默认主题**只测结构不变量**（不跑 `4.5 : 1` 断言）：暗色 `luminance(raised) > luminance(segment_track)`、`luminance(elevated) > luminance(surface) > luminance(canvas)`、`accent_foreground == white()`、`danger_fill_foreground == white()`、暗色 `danger_fill != danger_text`、`accent_hover` 保持不透明（`a == 1.0`）。
  - **高对比度模式**单独运行完整的阅读文本与控件 `>= 4.5 : 1` 对比度断言。
- **完整验收截图清单**：
  - 标准模式：`Light` / `Dark` × 前台活动窗口 & 非活动窗口 × `1×` / `2×` 分辨率，至少覆盖 `03`（单层查找高亮）、`31b`（200 万行整列命中）、`10`（主按钮与复选框白字白勾）、`20`（危险按钮红底白字）、`01`/`21`/`29`（深色分段控件极性与同排控件齐平）、`Log Y` 开与关两态、`18`/`23`（右键菜单抬升表面）、`19b`（次级按钮统一）、`16b`（筛选摘要对齐）、`24`（极简纯值浮层）、`30b`（错误页诊断框）以及 `14`（暗色筛选弹层与范围输入框高度）。
  - 高对比度模式：另拍一套亮/暗对照截图。

---

## 八、实施顺序与后续扩展

1. **阶段 1（本轮首要）**：落地 `GewuPalette` 34 个颜色 Token 与 `Default` 亮/暗主题（固定 `#007AFF` / `#0A84FF`，移除 `controlAccentColor` 读取与 `contrasting_ink`），按第四节、第六节完成全部控件状态统一与 V1–V7 视觉收口，通过结构不变量测试、`grep` 颜色检查及全套截图验收。
2. **阶段 2（本轮次要）**：在同套 Token 架构上落地三档高对比度模式（`跟随系统（默认）/ 关 / 开` + `>= 4.5 : 1` 断言）与非颜色提示（错误图标、图表刷选描边、系统“区分时不只用颜色”增强），并补拍高对比度亮/暗截图。
3. **以后（不在本轮范围）**：基于同一套 Token 扩展 `Catppuccin`（`Latte` / `Mocha`，并在其主题表内静态写死柔粉彩深字前景）以及偏好设置里的主题/外观切换器，不在本轮分散实现焦点。
