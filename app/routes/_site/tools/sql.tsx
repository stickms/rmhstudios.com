import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { SqlTool } from '@/components/toolbox/sql/SqlTool';

export const Route = createFileRoute('/_site/tools/sql')({
  head: definePage({
    path: '/tools/sql',
    title: "SQL Formatter and Minifier | RMH Studios",
    description:
      "Format SQL for PostgreSQL, MySQL, SQLite, SQL Server, BigQuery and more, or minify it.",
  }),
  component: SqlTool,
});
