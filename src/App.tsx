import { useEffect, useRef, useState, type SubmitEvent } from "react";
import { ArrowUp, Mic, MoreHorizontal, X, Keyboard } from "lucide-react";
import { getDatabaseStatus } from "./lib/database";
import MemoryLab from "./components/dev/MemoryLab";
import { suggestMemoryFromMessage } from "./lib/memories";
import { generateResponse } from "./lib/model";
import {
    createConversation,
    getMessages,
    listConversations,
    saveMessage,
    type Conversation,
    type Message,
} from "./lib/conversations";

import FarcronEntity, {
    type EntityState,
} from "./components/companion/FarcronEntity";

import "./App.css";

async function loadOrCreateConversation(): Promise<{
    conversation: Conversation;
    messages: Message[];
}> {
    const recentConversations = await listConversations(1);

    const conversation = recentConversations[0] ?? (await createConversation());

    const messages = await getMessages(conversation.id);

    return {
        conversation,
        messages,
    };
}

function App() {
    const [entityState, setEntityState] = useState<EntityState>("idle");

    const [menuOpen, setMenuOpen] = useState(false);
    const [typingOpen, setTypingOpen] = useState(false);
    const [draft, setDraft] = useState("");
    const [notice, setNotice] = useState("");

    const [conversationId, setConversationId] = useState<string | null>(null);

    const [messages, setMessages] = useState<Message[]>([]);

    const [isConversationReady, setIsConversationReady] = useState(false);

    const [isSaving, setIsSaving] = useState(false);

    const initializationRef = useRef<ReturnType<
        typeof loadOrCreateConversation
    > | null>(null);

    const [memoryLabOpen, setMemoryLabOpen] = useState(false);

    useEffect(() => {
        let cancelled = false;

        // Reuse the same initialization request during React StrictMode
        // development effect re-runs.
        const request =
            initializationRef.current ??
            (initializationRef.current = loadOrCreateConversation());

        request
            .then(({ conversation, messages: savedMessages }) => {
                if (cancelled) return;

                setConversationId(conversation.id);
                setMessages(savedMessages);
                setIsConversationReady(true);

                console.info("[Farcron] Conversation ready:", {
                    id: conversation.id,
                    messageCount: savedMessages.length,
                });
            })
            .catch((error) => {
                if (initializationRef.current === request) {
                    initializationRef.current = null;
                }

                if (cancelled) return;

                console.error(
                    "[Farcron] Conversation initialization failed:",
                    error,
                );

                setNotice(
                    "Unable to load local conversation. Please restart Farcron.",
                );
            });

        return () => {
            cancelled = true;
        };
    }, []);

    useEffect(() => {
        let cancelled = false;

        getDatabaseStatus()
            .then((status) => {
                if (cancelled) return;

                console.info("[Farcron] Database connected:", status);
            })
            .catch((error) => {
                if (cancelled) return;

                console.error("[Farcron] Database connection failed:", error);
            });

        return () => {
            cancelled = true;
        };
    }, []);

    useEffect(() => {
        if (!import.meta.env.DEV) return;

        function handleDevelopmentShortcut(event: KeyboardEvent) {
            if (
                event.ctrlKey &&
                event.shiftKey &&
                event.key.toLowerCase() === "m"
            ) {
                event.preventDefault();
                setMemoryLabOpen((open) => !open);
            }
        }

        window.addEventListener("keydown", handleDevelopmentShortcut);

        return () => {
            window.removeEventListener("keydown", handleDevelopmentShortcut);
        };
    }, []);

    const statusLabels: Record<EntityState, string> = {
        idle: "WITH YOU",
        listening: "LISTENING",
        thinking: "THINKING",
    };

    function handleMicrophone() {
        if (entityState === "listening") {
            setEntityState("idle");
            setNotice("Listening preview stopped.");
            return;
        }

        setNotice(
            "Microphone integration will be connected in a later milestone.",
        );

        setEntityState("listening");
    }

    async function handleSubmit(event: SubmitEvent<HTMLFormElement>) {
        event.preventDefault();

        const content = draft.trim();

        if (!content || !conversationId || !isConversationReady || isSaving) {
            return;
        }

        setIsSaving(true);
        setNotice("");

        try {
            // 1. Save the original user message.
            const savedMessage = await saveMessage(
                conversationId,
                "user",
                content,
            );

            setMessages((current) => [...current, savedMessage]);

            setDraft("");
            setTypingOpen(false);
            setMenuOpen(false);

            console.info("[Farcron] Message saved:", savedMessage);

            const totalMessages = messages.length + 1;

            const messageCountLabel = `${totalMessages} ${
                totalMessages === 1 ? "message" : "messages"
            }`;

            let resultNotice = `Message saved locally · ${messageCountLabel}`;

            try {
                // 2. Ask Rust to inspect the saved message.
                const suggestedMemory = await suggestMemoryFromMessage(
                    conversationId,
                    savedMessage.id,
                );

                // 3. Report a newly generated or existing suggestion.
                if (suggestedMemory) {
                    console.info(
                        "[Farcron] Memory suggestion:",
                        suggestedMemory,
                    );

                    resultNotice =
                        suggestedMemory.status === "pending"
                            ? "Memory suggestion ready for review · Ctrl + Shift + M"
                            : `Message saved. Existing memory found · ${messageCountLabel}`;
                }
            } catch (extractionError) {
                // The original message has already been saved.
                console.error(
                    "[Farcron] Memory extraction failed:",
                    extractionError,
                );

                resultNotice = `Message saved, but memory extraction failed · ${messageCountLabel}`;
            }

            // Generate a response through the Model Gateway.
            try {
                const generated = await generateResponse(conversationId);

                // Save the returned assistant message in React state.
                // Rust has already persisted it in SQLite.
                setMessages((current) => [...current, generated.message]);

                console.info("[Farcron] Model response:", generated);

                resultNotice += ` · Response saved (${generated.provider}/${generated.model})`;
            } catch (generationError) {
                console.error(
                    "[Farcron] Response generation failed:",
                    generationError,
                );

                resultNotice += " · Response generation failed";
            }

            setNotice(resultNotice);

            window.setTimeout(() => {
                setNotice("");
            }, 4000);
        } catch (error) {
            console.error("[Farcron] Message save failed:", error);

            setNotice("Couldn't save your message. Please try again.");
        } finally {
            setIsSaving(false);
        }
    }

    function openTyping() {
        setMenuOpen(false);
        setTypingOpen(true);
    }

    if (memoryLabOpen && import.meta.env.DEV) {
        return <MemoryLab onClose={() => setMemoryLabOpen(false)} />;
    }

    return (
        <main className="ambient-shell">
            <div className="ambient-backdrop" />

            <section className="companion-stage">
                <FarcronEntity state={entityState} />

                <div
                    className={`presence-indicator presence-indicator--${entityState}`}
                    role="status"
                    aria-live="polite"
                >
                    <span className="presence-dot" />
                    {statusLabels[entityState]}
                </div>
            </section>

            {notice && (
                <div className="ambient-notice" role="status">
                    {notice}
                </div>
            )}

            {typingOpen && (
                <form className="text-composer" onSubmit={handleSubmit}>
                    <button
                        type="button"
                        className="composer-close"
                        onClick={() => setTypingOpen(false)}
                        aria-label="Close text input"
                    >
                        <X size={17} />
                    </button>

                    <input
                        type="text"
                        value={draft}
                        onChange={(event) =>
                            setDraft(event.currentTarget.value)
                        }
                        placeholder={
                            isConversationReady
                                ? "Type something to Farcron..."
                                : "Preparing your conversation..."
                        }
                        aria-label="Message Farcron"
                        autoFocus
                        disabled={!isConversationReady || isSaving}
                    />

                    <button
                        className="composer-send"
                        type="submit"
                        disabled={
                            !draft.trim() || !isConversationReady || isSaving
                        }
                        aria-label="Send message"
                    >
                        <ArrowUp size={18} />
                    </button>
                </form>
            )}

            {menuOpen && (
                <div className="quick-menu">
                    <button type="button" onClick={openTyping}>
                        <Keyboard size={17} />
                        <span>Type a message</span>
                    </button>
                </div>
            )}

            <div className="ambient-controls">
                <button
                    type="button"
                    className={`control-button microphone-button ${
                        entityState === "listening" ? "is-active" : ""
                    }`}
                    onClick={handleMicrophone}
                    title="Voice interaction preview"
                    aria-label="Toggle listening preview"
                >
                    <Mic size={20} strokeWidth={1.8} />
                </button>

                <button
                    type="button"
                    className={`control-button menu-button ${
                        menuOpen ? "is-active" : ""
                    }`}
                    onClick={() => setMenuOpen((open) => !open)}
                    title="More interaction options"
                    aria-label="More options"
                    aria-expanded={menuOpen}
                >
                    <MoreHorizontal size={21} strokeWidth={1.8} />
                </button>
            </div>
        </main>
    );
}

export default App;
