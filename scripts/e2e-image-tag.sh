#!/bin/sh
branch=$(git symbolic-ref --short -q HEAD 2>/dev/null) || branch=
tag=$(printf '%s' "$branch" | LC_ALL=C tr 'A-Z' 'a-z' | LC_ALL=C tr -c 'a-z0-9_.-' '-' | sed 's/^[.-]*//' | LC_ALL=C cut -c1-128)
printf '%s\n' "${tag:-dev}"
