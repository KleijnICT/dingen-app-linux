# Beside a link run that ends in importing (DINGEN_LINK_STOP): removes the
# link state once the app has ended, as a restart that failed would, so the
# next start is stand-alone with an import already in the account (§6).
for _ in $(seq 1 2400); do
  grep -q "^dev: link stopped" "$WORK/app.log" 2>/dev/null && break
  sleep 0.05
done
rm -v "$WORK"/home-light/data/dingen/link-*.json
