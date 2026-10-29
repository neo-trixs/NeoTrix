# neobot ERP/CRM UI 设计重构方案
> 基于 NeoTrix 吸收的设计能力 (tasteskill v2 + design tokens + rakazo)

## 当前问题
1. **视觉层次不清** - KPI卡片/按钮/表格缺乏呼吸感
2. **密度过高** - padding/margin 数值偏小,信息拥挤
3. **交互反馈薄弱** - hover/active 状态对比度不足
4. **色彩单调** - 过度依赖 muted 色,缺乏强调层次
5. **typographic scale 未落实** - 字号跨度不够,标题不突出

## 设计原则 (tasteskill v2 核心)
- **No ornaments**: 不加装饰性元素,靠尺寸/留白/对比建立层次
- **Substance over style**: 实际内容优先,不用空洞的卡片墙
- **Real hierarchy**: 18-20px 标题 / 14-15px 正文 / 12px meta
- **Breathing room**: padding 最小 16px, card gap 最小 20px
- **Purposeful color**: 只在需要引导注意时用 accent

## 设计Token映射

### Typography Scale (tasteskill: 12/14/15/18/20/24)
```css
--font-meta: 12px;       /* timestamps, counts */
--font-body: 14px;       /* 正文,描述 */
--font-emphasis: 15px;   /* 强调文本,按钮 */
--font-subtitle: 18px;   /* 卡片标题 */
--font-title: 20px;      /* 区块标题 */
--font-display: 24px;    /* KPI 数值 */
```

### Spacing Scale
```css
--space-xs: 8px;
--space-sm: 12px;
--space-md: 16px;
--space-lg: 20px;
--space-xl: 24px;
--space-2xl: 32px;
```

### Color Semantic
```css
/* 从 nt-design-tokens 继承 */
--accent: var(--theme-accent);          /* CTA/高亮 */
--accent-hover: var(--theme-accent-active);
--success: var(--theme-state-success);
--danger: var(--theme-state-danger);

/* ERP 专用语义色 */
--erp-draft: #6C6C70;        /* 草稿灰 */
--erp-confirmed: #4ECB71;    /* 进行中绿 */
--erp-warning: #F59E0B;      /* 待处理橙 */
--erp-done: #22C55E;         /* 完成绿 */
--erp-cancelled: #EF4444;    /* 取消红 */
```

## 重构清单

### 1. ERP KPI 卡片
**当前**: padding 12/14, gap 6, 字号11/24
**改进**: padding 20, gap 10, 字号12/28, 增加 hover lift

### 2. ERP 按钮系统
**当前**: height 30, padding 0/12, 字号 small
**改进**: height 36, padding 0/16, 字号 emphasis(15px), 圆角 10px

### 3. ERP 表格/列表
**当前**: 密集排列, row padding 6-8
**改进**: row padding 12-14, header sticky 更明显

### 4. ERP 侧边导航
**当前**: module按钮 padding 9/12
**改进**: padding 12/16, active 状态用 accent 左侧指示条

### 5. ERP Topbar
**当前**: padding 16/20, height 隐式
**改进**: 固定 height 56px, padding 16/24, 增加阴影分离

### 6. Modal/Dropdown
**当前**: border-radius 12-16
**改进**: 统一 radius 16px, padding 20-24, backdrop blur

## 实施步骤
1. **创建 design-tokens.css** - 集中定义全部 token
2. **重构 02-main-css.html** - 应用新 scale 到 ERP 组件
3. **重构 03-panel-css.html** - 统一右侧面板样式
4. **更新 13-script-erp.html** - 调整 DOM 生成逻辑配合新样式
5. **测试三档**: 空态/单条/满载, 确保信息密度合理

## Anti-Slop Checklist
- [ ] 无渐变(除了光核三连)
- [ ] 无 drop-shadow(只用 box-shadow)
- [ ] 无 text-shadow
- [ ] 无装饰性 icon
- [ ] 字号对比度 ≥ 1.5 (12 vs 18, 14 vs 20)
- [ ] padding 最小档 ≥ 12px
- [ ] card gap ≥ 16px
- [ ] hover transform ≤ 2px (subtle lift)
- [ ] transition duration ≤ 200ms
