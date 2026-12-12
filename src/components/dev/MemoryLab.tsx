import { useCallback, useEffect, useState, type SubmitEvent } from "react";
import {
    Archive,
    ArrowLeft,
    Check,
    Plus,
    RefreshCw,
    Search,
    Trash2,
} from "lucide-react";

import {
    createMemory,
    deleteMemory,
    listMemories,
    searchMemories,
    setMemoryStatus,
    type Memory,
    type MemoryCategory,
    type MemoryStatus,
} from "../../lib/memories";
import { testModelConnection } from "../../lib/model";

import "./MemoryLab.css";

interface MemoryLabProps {
    onClose: () => void;
}

type MemoryFilter = MemoryStatus | "all";

const categoryLabels: Record<MemoryCategory, string> = {
    core: "Core",
    episodic: "Episodic",
    semantic: "Semantic",
    procedural: "Procedural",
};

const filters: { value: MemoryFilter; label: string }[] = [
    { value: "pending", label: "Pending" },
    { value: "approved", label: "Approved" },
    { value: "archived", label: "Archived" },
    { value: "all", label: "All memories" },
];

function MemoryLab({ onClose }: MemoryLabProps) {
    const [memories, setMemories] = useState<Memory[]>([]);
    const [activeFilter, setActiveFilter] = useState<MemoryFilter>("pending");

    const [category, setCategory] = useState<MemoryCategory>("semantic");

    const [content, setContent] = useState("");
    const [source, setSource] = useState("");

    const [searchQuery, setSearchQuery] = useState("");
    const [searchResults, setSearchResults] = useState<Memory[] | null>(null);

    const [isLoading, setIsLoading] = useState(false);
    const [isWorking, setIsWorking] = useState(false);
    const [error, setError] = useState("");
    const [notice, setNotice] = useState("");
    const [isTestingProvider, setIsTestingProvider] = useState(false);
    const [providerTest, setProviderTest] = useState<{
        provider: string;
        model: string;
        content: string;
    } | null>(null);
    const [providerTestError, setProviderTestError] = useState("");

    async function handleProviderTest() {
        if (isTestingProvider) return;

        setIsTestingProvider(true);
        setProviderTest(null);
        setProviderTestError("");

        try {
            const result = await testModelConnection();

            setProviderTest(result);

            console.info("[Farcron] Provider connection test:", result);
        } catch (error) {
            console.error("[Farcron] Provider test failed:", error);

            setProviderTestError(
                typeof error === "string"
                    ? error
                    : "Provider connection failed.",
            );
        } finally {
            setIsTestingProvider(false);
        }
    }

    const refreshMemories = useCallback(async () => {
        setIsLoading(true);
        setError("");

        try {
            const results = await listMemories(
                activeFilter === "all" ? undefined : activeFilter,
                100,
            );

            setMemories(results);
        } catch (err) {
            console.error("[Farcron] Memory loading failed:", err);
            setError("Unable to retrieve memories from the database.");
        } finally {
            setIsLoading(false);
        }
    }, [activeFilter]);

    useEffect(() => {
        void refreshMemories();
    }, [refreshMemories]);

    async function handleCreate(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();

        if (!content.trim() || isWorking) return;

        setIsWorking(true);
        setError("");
        setNotice("");

        try {
            const memory = await createMemory(
                category,
                content,
                source.trim() || undefined,
            );

            setContent("");
            setSource("");
            setNotice("Memory created and submitted for review.");

            if (activeFilter === "pending") {
                await refreshMemories();
            } else {
                setActiveFilter("pending");
            }

            console.info("[Farcron] Memory created:", memory);
        } catch (err) {
            console.error("[Farcron] Memory creation failed:", err);
            setError(
                typeof err === "string" ? err : "Unable to create memory.",
            );
        } finally {
            setIsWorking(false);
        }
    }

    async function handleSearch(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();

        const query = searchQuery.trim();

        if (!query || isWorking) return;

        setIsWorking(true);
        setError("");
        setNotice("");

        try {
            const results = await searchMemories(query, 50);
            setSearchResults(results);

            console.info("[Farcron] Memory search:", {
                query,
                resultCount: results.length,
            });
        } catch (err) {
            console.error("[Farcron] Memory search failed:", err);
            setError("Unable to search approved memories.");
            setSearchResults(null);
        } finally {
            setIsWorking(false);
        }
    }

    async function changeStatus(id: string, status: MemoryStatus) {
        if (isWorking) return;

        setIsWorking(true);
        setError("");
        setNotice("");

        try {
            await setMemoryStatus(id, status);
            setNotice(`Memory status changed to ${status}.`);

            await refreshMemories();
        } catch (err) {
            console.error("[Farcron] Memory update failed:", err);
            setError(
                typeof err === "string" ? err : "Unable to update memory.",
            );
        } finally {
            setIsWorking(false);
        }
    }

    async function handleDelete(id: string) {
        if (isWorking) return;

        const confirmed = window.confirm(
            "Permanently delete this memory? This cannot be undone.",
        );

        if (!confirmed) return;

        setIsWorking(true);
        setError("");
        setNotice("");

        try {
            await deleteMemory(id);
            setNotice("Memory permanently deleted.");

            await refreshMemories();
        } catch (err) {
            console.error("[Farcron] Memory deletion failed:", err);
            setError(
                typeof err === "string" ? err : "Unable to delete memory.",
            );
        } finally {
            setIsWorking(false);
        }
    }

    return (
        <main className="memory-lab">
            <header className="memory-lab-header">
                <div className="memory-lab-brand">
                    <div className="memory-lab-icon">F</div>

                    <div>
                        <h1>Memory Lab</h1>
                        <p>Farcron development environment</p>
                    </div>
                </div>

                <button
                    className="memory-back-button"
                    type="button"
                    onClick={onClose}
                >
                    <ArrowLeft size={16} />
                    Return to Farcron
                </button>
            </header>

            <section className="memory-lab-intro">
                <h2>Manage what Farcron remembers.</h2>

                <p>
                    Create, review, approve and manage information stored in
                    Farcron's local memory database.
                </p>
            </section>

            <section className="memory-panel memory-provider-panel">
                <div className="memory-panel-heading">
                    <div>
                        <span className="memory-eyebrow">MODEL GATEWAY</span>
                        <h3>Provider connection</h3>
                    </div>
                </div>

                <p className="memory-search-description">
                    Test the configured AI provider using a fixed test message.
                    No conversation history or personal memories are sent.
                </p>

                <button
                    className="memory-primary-button"
                    type="button"
                    onClick={handleProviderTest}
                    disabled={isTestingProvider}
                >
                    {isTestingProvider
                        ? "Testing connection..."
                        : "Test configured provider"}
                </button>

                {providerTest && (
                    <div className="memory-feedback">
                        <strong>Provider connected</strong>
                        <p>Provider: {providerTest.provider}</p>
                        <p>Model: {providerTest.model}</p>
                        <p>{providerTest.content}</p>
                    </div>
                )}

                {providerTestError && (
                    <div className="memory-feedback has-error" role="alert">
                        {providerTestError}
                    </div>
                )}
            </section>

            <div className="memory-lab-grid">
                <section className="memory-panel memory-create-panel">
                    <div className="memory-panel-heading">
                        <div>
                            <span className="memory-eyebrow">Memory input</span>
                            <h3>Create a memory</h3>
                        </div>

                        <Plus size={19} />
                    </div>

                    <form onSubmit={handleCreate}>
                        <label htmlFor="memory-category">Memory category</label>

                        <select
                            id="memory-category"
                            value={category}
                            onChange={(event) =>
                                setCategory(
                                    event.currentTarget.value as MemoryCategory,
                                )
                            }
                        >
                            {Object.entries(categoryLabels).map(
                                ([value, label]) => (
                                    <option key={value} value={value}>
                                        {label}
                                    </option>
                                ),
                            )}
                        </select>

                        <label htmlFor="memory-content">
                            What should Farcron remember?
                        </label>

                        <textarea
                            id="memory-content"
                            value={content}
                            onChange={(event) =>
                                setContent(event.currentTarget.value)
                            }
                            placeholder="Enter a fact, preference, experience or procedure..."
                            rows={5}
                            maxLength={10000}
                            required
                        />

                        <div className="memory-character-count">
                            {content.length.toLocaleString()} / 10,000
                        </div>

                        <label htmlFor="memory-source">
                            Information source
                            <span className="memory-optional">Optional</span>
                        </label>

                        <input
                            id="memory-source"
                            type="text"
                            value={source}
                            onChange={(event) =>
                                setSource(event.currentTarget.value)
                            }
                            placeholder="e.g. User-provided information"
                            maxLength={500}
                        />

                        <div className="memory-pending-note">
                            <span className="memory-pending-dot" />
                            New memories always enter pending review.
                        </div>

                        <button
                            className="memory-primary-button"
                            type="submit"
                            disabled={!content.trim() || isWorking}
                        >
                            <Plus size={17} />
                            {isWorking ? "Processing..." : "Save for review"}
                        </button>
                    </form>
                </section>

                <section className="memory-panel memory-manage-panel">
                    <div className="memory-panel-heading">
                        <div>
                            <span className="memory-eyebrow">
                                Memory management
                            </span>
                            <h3>Stored memories</h3>
                        </div>

                        <button
                            className="memory-icon-button"
                            type="button"
                            onClick={() => void refreshMemories()}
                            disabled={isLoading}
                            aria-label="Refresh memories"
                            title="Refresh"
                        >
                            <RefreshCw
                                size={17}
                                className={isLoading ? "memory-spinning" : ""}
                            />
                        </button>
                    </div>

                    <div className="memory-filter-tabs">
                        {filters.map((filter) => (
                            <button
                                key={filter.value}
                                type="button"
                                className={
                                    activeFilter === filter.value
                                        ? "is-active"
                                        : ""
                                }
                                onClick={() => setActiveFilter(filter.value)}
                            >
                                {filter.label}
                            </button>
                        ))}
                    </div>

                    <div className="memory-list">
                        {isLoading ? (
                            <div className="memory-empty-state">
                                Loading memories...
                            </div>
                        ) : memories.length === 0 ? (
                            <div className="memory-empty-state">
                                <span>No memories found.</span>
                                <p>Create your first memory using the form.</p>
                            </div>
                        ) : (
                            memories.map((memory) => (
                                <article
                                    className="memory-record"
                                    key={memory.id}
                                >
                                    <div className="memory-record-top">
                                        <span className="memory-category-tag">
                                            {categoryLabels[memory.category]}
                                        </span>

                                        <span
                                            className={`memory-status-tag status-${memory.status}`}
                                        >
                                            {memory.status}
                                        </span>
                                    </div>

                                    <p className="memory-record-content">
                                        {memory.content}
                                    </p>

                                    {memory.source && (
                                        <p className="memory-record-source">
                                            Source: {memory.source}
                                        </p>
                                    )}

                                    <div className="memory-record-meta">
                                        <span>
                                            Confidence:{" "}
                                            {Math.round(
                                                memory.confidence * 100,
                                            )}
                                            %
                                        </span>
                                        <span>
                                            {new Date(
                                                memory.createdAt,
                                            ).toLocaleString()}
                                        </span>
                                    </div>

                                    <div className="memory-record-actions">
                                        {memory.status === "pending" && (
                                            <button
                                                type="button"
                                                className="memory-action-approve"
                                                onClick={() =>
                                                    void changeStatus(
                                                        memory.id,
                                                        "approved",
                                                    )
                                                }
                                                disabled={isWorking}
                                            >
                                                <Check size={15} />
                                                Approve
                                            </button>
                                        )}

                                        {memory.status !== "archived" && (
                                            <button
                                                type="button"
                                                className="memory-action-neutral"
                                                onClick={() =>
                                                    void changeStatus(
                                                        memory.id,
                                                        "archived",
                                                    )
                                                }
                                                disabled={isWorking}
                                            >
                                                <Archive size={15} />
                                                Archive
                                            </button>
                                        )}

                                        {memory.status === "archived" && (
                                            <button
                                                type="button"
                                                className="memory-action-neutral"
                                                onClick={() =>
                                                    void changeStatus(
                                                        memory.id,
                                                        "pending",
                                                    )
                                                }
                                                disabled={isWorking}
                                            >
                                                Restore to review
                                            </button>
                                        )}

                                        <button
                                            type="button"
                                            className="memory-action-delete"
                                            onClick={() =>
                                                void handleDelete(memory.id)
                                            }
                                            disabled={isWorking}
                                            aria-label="Delete memory"
                                            title="Permanently delete"
                                        >
                                            <Trash2 size={15} />
                                        </button>
                                    </div>
                                </article>
                            ))
                        )}
                    </div>
                </section>
            </div>

            <section className="memory-panel memory-search-panel">
                <div className="memory-panel-heading">
                    <div>
                        <span className="memory-eyebrow">Retrieval</span>
                        <h3>Search approved knowledge</h3>
                    </div>

                    <Search size={19} />
                </div>

                <p className="memory-search-description">
                    Search checks approved memories only. Pending and archived
                    information is excluded.
                </p>

                <form className="memory-search-form" onSubmit={handleSearch}>
                    <input
                        type="search"
                        value={searchQuery}
                        onChange={(event) => {
                            setSearchQuery(event.currentTarget.value);
                            setSearchResults(null);
                        }}
                        placeholder="Search for something Farcron knows..."
                        maxLength={200}
                    />

                    <button
                        type="submit"
                        disabled={!searchQuery.trim() || isWorking}
                    >
                        <Search size={16} />
                        Search
                    </button>
                </form>

                {searchResults !== null && (
                    <div className="memory-search-results">
                        <div className="memory-search-results-heading">
                            {searchResults.length} approved{" "}
                            {searchResults.length === 1 ? "result" : "results"}
                        </div>

                        {searchResults.length === 0 ? (
                            <p className="memory-empty-state">
                                No matching approved memories were found.
                            </p>
                        ) : (
                            searchResults.map((memory) => (
                                <article
                                    className="memory-search-result"
                                    key={memory.id}
                                >
                                    <span className="memory-category-tag">
                                        {categoryLabels[memory.category]}
                                    </span>
                                    <p>{memory.content}</p>
                                    {memory.source && (
                                        <span className="memory-record-source">
                                            Source: {memory.source}
                                        </span>
                                    )}
                                </article>
                            ))
                        )}
                    </div>
                )}
            </section>

            {(error || notice) && (
                <div
                    className={`memory-feedback ${error ? "has-error" : ""}`}
                    role="status"
                    aria-live="polite"
                >
                    {error || notice}
                </div>
            )}

            <footer className="memory-lab-footer">
                Farcron . Local Memory Engine . Development Build.
            </footer>
        </main>
    );
}

export default MemoryLab;
