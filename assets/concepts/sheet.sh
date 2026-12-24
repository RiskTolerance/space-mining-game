#!/bin/zsh
# sheet.sh <raw-prefix> <out.jpg> "<name>|<line>" "<name>|<line>" "<name>|<line>"
# Columns are concepts; rows are hero, seat view, then side, top and front at one scale.
set -e
RAWP=$1; OUT=$2; shift 2
T=$(mktemp -d)
BG='#16181c'; PAPER='#E9E6DF'
FONT=/System/Library/Fonts/HelveticaNeue.ttc
tag() { magick "$1" -gravity northwest -font $FONT -pointsize 20 -fill "$2" -annotate +14+10 "$3" "$1"; }
i=1
cols=()
for spec in "$@"; do
  name=${spec%%|*}; line=${spec#*|}
  p=${RAWP}${i}
  magick $p-hero.png -background $BG -flatten -resize 900x $T/h.png
  magick $p-${SECOND:-seat}.png -background $BG -flatten -resize 900x $T/s.png
  tag $T/s.png "#9aa0a6" "${LABEL2:-PILOT'S SEAT (CAB HIDDEN)}"
  for v in side top; do
    magick $p-$v.png -alpha extract -negate +level-colors '#1b1b1b',$PAPER -resize 900x $T/$v.png
    tag $T/$v.png '#7a7a7a' "${(U)v}"
  done
  magick $p-front.png -alpha extract -negate +level-colors '#1b1b1b',$PAPER -resize 540x -gravity center -background $PAPER -extent 900x540 $T/front.png
  tag $T/front.png '#7a7a7a' "FRONT"
  magick -size 900x112 xc:$BG -font $FONT -fill white -pointsize 40 -annotate +22+54 "$i  ${(U)name}" \
    -fill '#b4b8bc' -pointsize 21 -annotate +24+92 "$line" $T/head.png
  magick $T/head.png $T/h.png $T/s.png $T/side.png $T/top.png $T/front.png -background $BG -splice 0x6 -append $T/col$i.png
  cols+=$T/col$i.png
  i=$((i+1))
done
magick $cols -bordercolor $BG -border 6 +append -quality 86 $OUT
rm -rf $T
