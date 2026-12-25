#!/usr/bin/env bash
# Measures the installed app on an emulator and prints the numbers. Nothing is stored.
#
#   start [count]         cold starts: the first picture, and when the first screen has its data
#   memory                memory of the app and its WebView now
#   background [seconds]  what the app does with the screen off
#
# A real phone is refused unless --phone comes first. ANDROID_SERIAL chooses the device.
set -euo pipefail
app=vn.fluxion.fitnesscircle
if [ "${1:-}" = --phone ]; then
  shift
elif [ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" != 1 ] &&
  [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" != 1 ]; then
  echo "This is not an emulator. Use --phone if it is meant." >&2
  exit 1
fi

# Median and 90th percentile of the numbers on standard input.
summary() {
  sort -n | awk -v name="$1" '{ v[NR] = $1 } END {
    printf "%-28s median %5d ms   90%% %5d ms   highest %5d ms   (%d starts)\n",
      name, v[int((NR + 1) / 2)], v[int(NR * 0.9 + 0.999)], v[NR], NR }'
}

start() {
  local count="${1:-20}" picture="" usable="" begin ready
  for _ in $(seq "$count"); do
    adb shell am force-stop "$app"
    adb logcat -c
    sleep 1
    picture+="$(adb shell am start -S -W -n "$app/.MainActivity" | awk '/^TotalTime/ { print $2 }' | tr -d '\r')"$'\n'
    for _ in $(seq 50); do
      # Both times come from the clock of the device.
      ready="$(adb logcat -d -v epoch -s RustStdoutStderr:* | awk '$NF == "ready" { print $1; exit }')"
      [ -z "$ready" ] || break
      sleep 0.1
    done
    begin="$(adb logcat -d -v epoch -s ActivityTaskManager:I | awk -v app="$app" '/START u/ && index($0, app) { print $1; exit }')"
    [ -n "$ready" ] && [ -n "$begin" ] || { echo "The app was not ready after 5 s" >&2; exit 1; }
    usable+="$(awk -v a="$begin" -v b="$ready" 'BEGIN { printf "%d", (b - a) * 1000 }')"$'\n'
  done
  printf %s "$picture" | summary "First picture (TotalTime)"
  printf %s "$usable" | summary "First screen has its data"
}

memory() {
  local id name size
  # By process number, because dumpsys does not know the WebView's process by its name.
  adb shell ps -A -o PID,NAME | tr -d '\r' | grep -E " $app|webview.*sandboxed" | while read -r id name; do
    size="$(adb shell dumpsys meminfo "$id" < /dev/null | awk '/TOTAL PSS:/ { print $3; exit }')"
    printf '%-100s %6d MB\n' "$name" "$((${size:-0} / 1024))"
  done
}

background() {
  local seconds="${1:-600}"
  adb shell input keyevent KEYCODE_SLEEP
  adb shell dumpsys battery unplug > /dev/null
  adb shell dumpsys batterystats --reset > /dev/null
  sleep "$seconds"
  adb shell dumpsys batterystats --charged "$app" | grep -E "Wake lock|Sensor|GPS|Total cpu time|Foreground service" || true
  echo "Alarms:"
  adb shell dumpsys alarm | grep -F "tag=*walarm*:$app" | sort | uniq -c || true
  echo "Location requests:"
  # Without the list of past events.
  adb shell dumpsys location | sed "/Event Log:/,\$d" | grep -c "$app.*Request\[" || true
  adb shell dumpsys battery reset
  adb shell input keyevent KEYCODE_WAKEUP
}

case "${1:-}" in
  start | memory | background) "$@" ;;
  *) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 1 ;;
esac
