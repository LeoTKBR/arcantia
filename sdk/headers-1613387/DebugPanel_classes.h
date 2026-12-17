// Class DebugPanel.DebugPanel
// Size: 0x360 (Inherited: 0x28)
struct UDebugPanel : UObject {
	char pad_28[0x30]; // 0x28(0x30)
	struct FDebugPanelControl Controls[0x4]; // 0x58(0x300)
	bool bVisible; // 0x358(0x01)
	char pad_359[0x7]; // 0x359(0x07)
};

// Class DebugPanel.DebugPanelComponent
// Size: 0x128 (Inherited: 0xd0)
struct UDebugPanelComponent : UActorComponent {
	struct TMap<struct FName, int32_t> IntVariables; // 0xd0(0x50)
	struct UDebugPanel* Panel; // 0x120(0x08)

	void ShowPanel(bool Show); // Function DebugPanel.DebugPanelComponent.ShowPanel // (Final|Native|Public|BlueprintCallable) // @ game+0x1432f40
	bool SetVisible(enum class EDebugPanelControlID controlID, bool Visible); // Function DebugPanel.DebugPanelComponent.SetVisible // (Final|Native|Public|BlueprintCallable) // @ game+0x1432d50
	bool SetupShadow(enum class EDebugPanelControlID controlID, struct FVector2D ShadowOffset, struct FLinearColor shadowColor); // Function DebugPanel.DebugPanelComponent.SetupShadow // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1432e20
	bool SetTextAndColor(enum class EDebugPanelControlID controlID, struct FString Text, struct FLinearColor Color); // Function DebugPanel.DebugPanelComponent.SetTextAndColor // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1432c10
	bool SetText(enum class EDebugPanelControlID controlID, struct FString Text); // Function DebugPanel.DebugPanelComponent.SetText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432b20
	bool SetFont(enum class EDebugPanelControlID controlID, struct FSlateFontInfo font); // Function DebugPanel.DebugPanelComponent.SetFont // (Final|Native|Public|BlueprintCallable) // @ game+0x14329b0
	bool SetColor(enum class EDebugPanelControlID controlID, struct FLinearColor Color); // Function DebugPanel.DebugPanelComponent.SetColor // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x14328d0
	bool PanelVisible(); // Function DebugPanel.DebugPanelComponent.PanelVisible // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x14328a0
	bool IsMultilineText(enum class EDebugPanelControlID controlID); // Function DebugPanel.DebugPanelComponent.IsMultilineText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432810
	void HidePanel(); // Function DebugPanel.DebugPanelComponent.HidePanel // (Final|Native|Public|BlueprintCallable) // @ game+0x14327f0
	bool EnableMultilineText(enum class EDebugPanelControlID controlID, int32_t lineLimit); // Function DebugPanel.DebugPanelComponent.EnableMultilineText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432720
	bool DisableMultilineText(enum class EDebugPanelControlID controlID); // Function DebugPanel.DebugPanelComponent.DisableMultilineText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432690
	bool CreateUnique(struct UWorld* onlyForWorld); // Function DebugPanel.DebugPanelComponent.CreateUnique // (Final|Native|Public|BlueprintCallable) // @ game+0x14325c0
	bool CreateShared(struct FName ID, struct UWorld* onlyForWorld); // Function DebugPanel.DebugPanelComponent.CreateShared // (Final|Native|Public|BlueprintCallable) // @ game+0x14324f0
	bool Created(); // Function DebugPanel.DebugPanelComponent.Created // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1432660
	bool ClearText(enum class EDebugPanelControlID controlID); // Function DebugPanel.DebugPanelComponent.ClearText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432460
	bool ClearScrollingText(); // Function DebugPanel.DebugPanelComponent.ClearScrollingText // (Final|Native|Public|BlueprintCallable) // @ game+0x1432430
	bool AppendTextLine(struct FString Text); // Function DebugPanel.DebugPanelComponent.AppendTextLine // (Final|Native|Public|BlueprintCallable) // @ game+0x1432380
};

// Class DebugPanel.DebugPanelImGuiWindow
// Size: 0x40 (Inherited: 0x28)
struct UDebugPanelImGuiWindow : UObject {
	char pad_28[0x18]; // 0x28(0x18)
};

