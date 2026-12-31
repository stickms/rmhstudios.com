/** SQL formatting for seven dialects, which is `sql-formatter`'s: no Rust crate covers them. */
import { formatSql } from '@/lib/toolbox/sql';
import { register } from './register';

register('sql', { format: formatSql });
