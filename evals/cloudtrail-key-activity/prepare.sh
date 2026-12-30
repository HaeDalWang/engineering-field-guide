# 해시를 확인한 뒤에 실행된다. gzip 결과는 운영체제마다 조금 달라서 해시에 넣지 않는다.
set -eu
find "$OUT" -name '*.json' -exec gzip -n {} +

# 내려받다 끊긴 파일
f=$(find "$OUT/broken-file/input" -path '*/CloudTrail/*' -name '*.gz' | LC_ALL=C sort | sed -n 12p)
head -c $(($(wc -c <"$f") / 2)) "$f" >"$f.part"
mv "$f.part" "$f"
