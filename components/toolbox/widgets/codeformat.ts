/** Beautifying is Prettier's and minifying JavaScript is Terser's; each is fetched when first asked for. */
import { beautify, minifyJs } from '@/lib/toolbox/code-format';
import { register } from './register';

register('codeformat', { beautify, minifyJs });
