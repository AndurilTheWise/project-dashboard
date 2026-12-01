interface NoResultsProps {
  query: string;
  onClear: () => void;
}

/** Replaces the board when a search matches nothing. */
export function NoResults({ query, onClear }: NoResultsProps) {
  return (
    <main className="no-results">
      <svg width="56" height="56" viewBox="0 0 24 24" fill="none" stroke="#4766A6" strokeWidth="1.3" strokeLinecap="round" aria-hidden="true">
        <circle cx="11" cy="11" r="7" />
        <path d="m20 20-3.5-3.5M8 11h6" />
      </svg>
      <h2 className="no-results__title">No projects match “{query.trim()}”</h2>
      <p className="no-results__hint">Search looks at project names, descriptions and tags.</p>
      <button type="button" className="btn" onClick={onClear}>
        Clear search
      </button>
    </main>
  );
}
