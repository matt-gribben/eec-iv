import sys, re, html
s = open(sys.argv[1], encoding='utf-8', errors='ignore').read()
s = re.sub(r'(?is)<(script|style|noscript)[^>]*>.*?</\1>', ' ', s)
s = re.sub(r'(?i)<br\s*/?>|</p>|</div>|</tr>|</li>|</h\d>', '\n', s)
s = re.sub(r'(?i)</td>|</th>', ' | ', s)
s = re.sub(r'<[^>]+>', '', s)
s = html.unescape(s)
for line in s.splitlines():
    line = re.sub(r'[ \t]+', ' ', line).strip()
    if line: print(line)
