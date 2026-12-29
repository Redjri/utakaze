#!/bin/bash
# Menyusun Utakaze Camera untuk Android tanpa Android Studio. Dijalankan di Linux (Ubuntu/Debian):
#   sudo apt install aapt apksigner zipalign dalvik-exchange libandroid-23-java openjdk-21-jdk-headless lld
#   rustup target add wasm32-unknown-unknown
#   bash tools/build_android.sh
# Hasilnya Utakaze-Camera.apk di folder proyek.
set -e
cd "$(dirname "$0")/.."
SDK=${ANDROID_JAR:-/usr/lib/android-sdk/platforms/android-23/android.jar}
KEY=android/utakaze.keystore
OUT=target/android
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r a b c <<< "$VERSION"
CODE=$((a * 10000 + b * 100 + c))
rm -rf $OUT && mkdir -p $OUT/assets/www/fonts $OUT/classes $OUT/gen

echo "1. Inti Rust menjadi WebAssembly"
if [ -z "$SKIP_RUST" ]; then
  (cd android/core && RUSTFLAGS="-C target-feature=+simd128,+bulk-memory,+nontrapping-fptoint" cargo build --release --target wasm32-unknown-unknown)
fi
cp android/core/target/wasm32-unknown-unknown/release/utakaze_phone.wasm $OUT/assets/www/utakaze.wasm
cp assets/reading/* $OUT/assets/www/
cp android/web/* $OUT/assets/www/
rm $OUT/assets/www/sw.js $OUT/assets/www/manifest.webmanifest # hanya untuk versi iPhone dan browser
cp assets/fonts/{zen-kaku-gothic-new,anton,pacifico,caveat,bangers,permanent-marker,press-start-2p}-*.ttf assets/fonts/shippori-mincho-600.ttf assets/fonts/LICENSE-shippori-mincho.txt assets/fonts/LICENSE-{zen-kaku-gothic-new,anton,pacifico,caveat,bangers,permanent-marker,press-start-2p}.txt $OUT/assets/www/fonts/

echo "2. Bagian Java"
# Pustaka Android 23 belum mengenal supportsPictureInPicture (Android 7 ke atas). Saat menyusun dipakai atribut
# benar/salah lain yang nomornya paling besar, lalu nomornya diganti di manifes jadinya.
OLD=supportsLaunchVoiceAssistFromKeyguard
# foregroundServiceType (Android 10 ke atas) juga begitu: breakStrategy "balanced" sama-sama bernilai 2.
sed "s/supportsPictureInPicture/$OLD/; s/foregroundServiceType=\"mediaPlayback\"/breakStrategy=\"balanced\"/" android/app/AndroidManifest.xml > $OUT/AndroidManifest.xml
aapt package -f -m -J $OUT/gen -M $OUT/AndroidManifest.xml -S android/app/res -I "$SDK"
javac -nowarn -source 8 -target 8 -Xlint:-options -bootclasspath "$SDK" -d $OUT/classes $(find android/app/src $OUT/gen -name '*.java')
dalvik-exchange --dex --min-sdk-version=26 --output=$OUT/classes.dex $OUT/classes

echo "3. APK"
aapt package -f -M $OUT/AndroidManifest.xml -S android/app/res -A $OUT/assets -I "$SDK" -0 arsc -0 wasm \
  --version-name "$VERSION" --version-code "$CODE" -F $OUT/plain.apk
(cd $OUT && mkdir -p made && unzip -qo plain.apk AndroidManifest.xml -d made && aapt remove plain.apk AndroidManifest.xml && python3 - << 'END'
from struct import pack
data = open('made/AndroidManifest.xml', 'rb').read()
for old, new in ((0x010104f1, 0x010104f7), (0x010104dd, 0x01010599)):
    assert data.count(pack('<I', old)) == 1, 'nomor atributnya tidak ditemukan'
    data = data.replace(pack('<I', old), pack('<I', new))
open('made/AndroidManifest.xml', 'wb').write(data)
END
cd made && aapt add ../plain.apk AndroidManifest.xml > /dev/null && cd .. && aapt add plain.apk classes.dex > /dev/null)
# zipalign kadang salah menghitung zip buatan aapt, jadi berkas yang tidak dikompres diratakan di sini
python3 - $OUT/plain.apk $OUT/aligned.apk << 'END'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as old, zipfile.ZipFile(sys.argv[2], 'w') as new:
    for item in old.infolist():
        entry = zipfile.ZipInfo(item.filename, item.date_time)
        entry.compress_type, entry.external_attr = item.compress_type, item.external_attr
        if item.compress_type == zipfile.ZIP_STORED:
            start = new.fp.tell() + 30 + len(item.filename.encode())
            entry.extra = bytes(-start % 4)
        new.writestr(entry, old.read(item))
END
zipalign -c 4 $OUT/aligned.apk
if [ ! -f $KEY ]; then
  # Kunci ini milik Anda. HP hanya mau memperbarui aplikasi yang ditandatangani kunci yang sama.
  keytool -genkeypair -keystore $KEY -storepass utakaze -keypass utakaze -alias utakaze -keyalg RSA -keysize 3072 -validity 10950 -dname "CN=Utakaze" 2> /dev/null
  echo "   Kunci baru dibuat di $KEY. Simpan baik-baik dan jangan dibagikan."
fi
apksigner sign --ks $KEY --ks-pass pass:utakaze --out Utakaze-Camera.apk $OUT/aligned.apk
rm -f Utakaze-Camera.apk.idsig
apksigner verify Utakaze-Camera.apk && ls -lh Utakaze-Camera.apk
