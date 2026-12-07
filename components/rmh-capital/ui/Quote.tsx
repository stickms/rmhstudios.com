/** A quotation set large and expanded, with its attribution. Quotation marks come from the language (`quotes`). */
export interface QuoteProps {
  text: string;
  by?: string;
  role?: string;
  size?: 'large' | 'medium';
  className?: string;
}

export function Quote({ text, by, role, size = 'large', className = '' }: QuoteProps) {
  return (
    <figure className={`rc-quote rc-quote--${size} ${className}`.trim()}>
      <blockquote className="rc-quote-text">
        <p>{text}</p>
      </blockquote>
      {by ? (
        <figcaption className="rc-quote-by rc-t-small">
          <span className="rc-quote-name">{by}</span>
          {role ? <span className="rc-quote-role">{role}</span> : null}
        </figcaption>
      ) : null}
    </figure>
  );
}
