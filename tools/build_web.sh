#!/bin/bash
# Menyusun Utakaze Camera untuk iPhone dan browser ke docs/camera, yang ditampilkan GitHub Pages.
# Jalankan sesudah tools/build_android.sh, karena memakai inti WebAssembly yang sama.
# Font di docs/camera/font tidak ikut dibuat ulang. Semuanya Noto Sans yang sudah diperkecil.
set -e
cd "$(dirname "$0")/.."
OUT=docs/camera
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
find $OUT -maxdepth 1 -type f -delete
mkdir -p $OUT/fonts
cp android/web/* assets/reading/* $OUT/
cp android/core/target/wasm32-unknown-unknown/release/utakaze_phone.wasm $OUT/utakaze.wasm
cp assets/fonts/{zen-kaku-gothic-new,anton,pacifico,caveat,bangers,permanent-marker,press-start-2p}-*.ttf assets/fonts/shippori-mincho-600.ttf assets/fonts/LICENSE-shippori-mincho.txt assets/fonts/LICENSE-{zen-kaku-gothic-new,anton,pacifico,caveat,bangers,permanent-marker,press-start-2p}.txt $OUT/fonts/
rsvg-convert -w 512 -h 512 assets/icon/utakaze.svg -o $OUT/icon-512.png
# iPhone membuat sudutnya sendiri dan mengganti bagian bening dengan hitam, jadi latarnya diisi
rsvg-convert -w 180 -h 180 -b '#182126' assets/icon/utakaze.svg -o $OUT/icon-180.png
echo "$VERSION" > $OUT/version.txt
touch docs/.nojekyll
# Nomor versinya ikut berubah kalau satu berkas saja berubah, jadi iPhone selalu tahu ada yang baru
FILES=$(cd $OUT && find . -maxdepth 2 -type f -not -name sw.js -not -path './font/*' -not -name '*.txt' | sort)
PRINT=$(cd $OUT && cat $FILES version.txt | sha256sum | cut -c1-10)
LIST=$(echo "./ version.txt $FILES" | tr ' ' '\n' | sed "s#^\./\(.\)#\1#; s#.*#'&'#" | paste -sd, -)
sed -i "s#^const VERSION = .*#const VERSION = '$VERSION-$PRINT', FILES = [$LIST];#" $OUT/sw.js
grep "^const VERSION" $OUT/sw.js
du -sh $OUT
