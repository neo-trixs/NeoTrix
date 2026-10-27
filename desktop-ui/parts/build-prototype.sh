#!/bin/sh
# 拼装真源：desktop-ui/parts/*.html → desktop-ui/prototype/index.html
# parts 是唯一真源；index.html 是产物（勿手改产物）。
# 顺序严格：
#   01-head        : <html><head>（CSS 变量等，未闭合 </head>）
#   02/03-css      : head 内部 CSS
#   04-sidebar     : </head><body><div id="app"><aside ...>（打开 body + app + sidebar）
#   05-main-panel  : 主应用内容，闭合 #app
#   00-login       : 登录覆盖层（fixed，作为 body 直接子元素，必须在 <script> 之外）
#   06-11 script   : 各类脚本（06 打开 <script>，12 关闭）
#   00-login-script: 登录逻辑（并入同一 <script> 块）
#   12-script-boot : boot() 检查登录状态并启动主应用；闭合 </script></body></html>
# ⛔ 00-login.html 必须排在 06 之前：它是纯 HTML，落在 <script> 内会变成语法错误
#   （2026-10-27 实测：整页启动脚本失效、分隔线/交互全无）。
set -eu
cd "$(dirname "$0")"
cat 01-head.html \
    02-main-css.html \
    03-panel-css.html \
    15-composer-css.html \
    04-avatar-css-sidebar.html \
    05-main-panel.html \
    00-login.html \
    06-script-avatar.html \
    07-script-utils-panel.html \
    08-script-loaders.html \
    09-script-desktop-routines.html \
    10-script-chat.html \
    11-script-genui.html \
    13-script-erp.html \
    16-script-composer.html \
    00-login-script.html \
    12-script-boot.html \
    > ../prototype/index.html
echo "assembled: $(wc -c < ../prototype/index.html) bytes"
