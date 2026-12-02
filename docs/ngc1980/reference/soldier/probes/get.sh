#!/bin/bash
# get.sh URL OUT  (generic UA; nothing identifying)
curl -sSL --max-time 120 -A 'texture-tools/1.0' -o "$2" "$1" -w '%{http_code} %{size_download} %{content_type}\n'
