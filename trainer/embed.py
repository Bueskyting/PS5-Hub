import os, sys
d = open(sys.argv[1], encoding='utf-8').read()
bg = os.path.join(os.path.dirname(sys.argv[1]), 'bg.webp')
if not os.path.exists(bg): bg, d = None, d.replace(',url(/bg.webp) 50% 35%/cover', '')
q = lambda s: '"' + s.replace('\\', '\\\\').replace('"', '\\"').replace('?', '\\?') + '\\n"'
open(sys.argv[2], 'w', encoding='utf-8', newline='\n').write('static const char PAGE[] =\n' + '\n'.join(q(l) for l in d.splitlines()) + ';\n')
if bg: # the picture behind the page
    b = open(bg, 'rb').read()
    open(sys.argv[2], 'a', encoding='utf-8', newline='\n').write('#define HAS_BG\nstatic const unsigned char BG[] = {\n' + '\n'.join(','.join(map(str, b[i:i + 64])) + ',' for i in range(0, len(b), 64)) + '\n};\n')
