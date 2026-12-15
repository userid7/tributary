-- Word list of the search index, read for spelling correction of searches with no hits.
CREATE VIRTUAL TABLE pages_fts_vocab USING fts5vocab(pages_fts, 'row');
