for v in web1 web; do : > /obra/web.vol; bash /trabajo/docker/sirve.sh graba 2>/dev/null; sleep 1; curl -s -o /dev/null localhost:8604/; curl -s -o /dev/null localhost:8602/node/1; cp /obra/web.vol /obra/$v.vol2; grep ^F /obra/web.vol | awk '{print $2,$3,$(NF-1),$NF}' | sort -u > /tmp/$v.h; done; comm -13 /tmp/web1.h /tmp/web.h | wc -l
fn=$(comm -13 /tmp/web1.h /tmp/web.h | awk 'NR==1{print " "$3" "$4}'); echo "$fn"
for v in web web1; do awk -v f="$fn" 'index($0,"F ")==1{p=index($0,f)>0} p' /obra/$v.vol2 > /tmp/$v.f; done; diff /tmp/web1.f /tmp/web.f | head -12
