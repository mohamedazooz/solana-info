import re
import urllib.request

url = "https://docs.anza.xyz/consensus/alpenglow"
request = urllib.request.Request(url, headers={"User-Agent": "SolanaInfoResearch/1.0"})
with urllib.request.urlopen(request, timeout=40) as response:
    text = response.read().decode("utf-8", errors="replace")
print("bytes", len(text))
links = sorted(set(re.findall(r"https://github.com/[^\"'\s>]+", text)))
for link in links:
    print(link)
print("--- snippets ---")
for match in re.finditer(r".{30}(edit|github|raw).{50}", text, re.IGNORECASE):
    print(match.group(0).replace("\n", " ")[:140])
