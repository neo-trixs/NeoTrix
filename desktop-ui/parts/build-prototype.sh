#!/bin/sh
# 拼装真源：desktop-ui/parts/*.html → desktop-ui/prototype/index.html
# parts 是唯一真源；index.html 是产物（勿手改产物）。
set -eu
cd "$(dirname "$0")"
cat [0-9][0-9]-*.html > ../prototype/index.html
echo "assembled: $(wc -c < ../prototype/index.html) bytes"
