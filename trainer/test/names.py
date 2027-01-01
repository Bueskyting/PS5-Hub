"""the page and the program must offer the same places and the same switches"""
import re
def text(p): return open(p, encoding='utf-8').read()
page = text('src/page.html')
c = re.search(r'PLACE\[PLACES\] = \{(.*?)\}\};', text('src/more.h'), re.S).group(1)
p = re.search(r'const PLACES=\[(.*?)\];', page).group(1)
assert re.findall(r'"([^"]+)"', c) == re.findall(r"'([^']+)'", p), 'the places on the page are not the ones in more.h'
n = re.findall(r'"(\w+)"', re.search(r'NAME\[SW_COUNT\] = \{(.*?)\};', text('src/core.c'), re.S).group(1))
g = re.findall(r"[\[,]\['([a-z]+)','", page)
assert sorted(n) == sorted(g), (sorted(n), sorted(g))
print('page and program agree:', len(n), 'switches')
