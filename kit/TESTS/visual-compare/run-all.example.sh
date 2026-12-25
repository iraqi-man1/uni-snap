#!/bin/bash
# Re-sync the kit, then re-check every comparison: specimens (light + dark), hover/focus states, navigation in each position.
S=/tmp/claude-0/-home-user-UniArchive/3097f896-802d-5143-9694-10de0e5bbbd6/scratchpad
cd $S && bash sync-check.sh | tail -1
cd $S/spec
ex() { node extract.cjs "$1" "$2" $3 >/dev/null || echo "EXTRACT FAILED $2"; }
ex http://localhost:1431/spec.html ua.json; ex http://localhost:1430/spec.html kit.json
ex http://localhost:1431/spec.html ua-dark.json dark; ex http://localhost:1430/spec.html kit-dark.json dark
echo "specimens light: $(node compare.cjs ua.json kit.json | tail -1)"
echo "specimens dark:  $(node compare.cjs ua-dark.json kit-dark.json | tail -1)"
node states.cjs http://localhost:1431/spec.html ua-states.json >/dev/null && node states.cjs http://localhost:1430/spec.html kit-states.json >/dev/null
node -e 'const fs=require("fs");const a=JSON.parse(fs.readFileSync("ua-states.json")),b=JSON.parse(fs.readFileSync("kit-states.json"));let d=0;for(const k of ["hover","focus"]){if(a[k].length!==b[k].length)d++;for(let i=0;i<Math.min(a[k].length,b[k].length);i++)for(const p of Object.keys(a[k][i]))if(p!=="idx"&&a[k][i][p]!==b[k][i][p])d++}console.log("states diffs: "+d)'
for cfg in "top full" "start full" "end full" "bottom full" "start mini" "top mini" "start auto"; do set -- $cfg; n=$1-$2
  ex "http://localhost:1431/spec-nav.html?pos=$1&size=$2" ua-nav-$n.json; ex "http://localhost:1430/spec-nav.html?pos=$1&size=$2" kit-nav-$n.json
  echo "nav $n: $(node compare-text.cjs ua-nav-$n.json kit-nav-$n.json | tail -3 | tr '\n' ' ')"
done
