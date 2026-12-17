// ScriptStruct ChromaSDKPlugin.ChromaSDKAppInfoType
// Size: 0x48 (Inherited: 0x0)
struct FChromaSDKAppInfoType {
	struct FString Title; // 0x0(0x10)
	struct FString Description; // 0x10(0x10)
	struct FString Author_Name; // 0x20(0x10)
	struct FString Author_Contact; // 0x30(0x10)
	int32_t SupportedDevice; // 0x40(0x04)
	int32_t Category; // 0x44(0x04)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKColorFrame1D
// Size: 0x18 (Inherited: 0x0)
struct FChromaSDKColorFrame1D {
	struct TArray<struct FLinearColor> Colors; // 0x0(0x10)
	char pad_10[0x8]; // 0x10(0x08)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKColorFrame2D
// Size: 0x18 (Inherited: 0x0)
struct FChromaSDKColorFrame2D {
	struct TArray<struct FChromaSDKColors> Colors; // 0x0(0x10)
	char pad_10[0x8]; // 0x10(0x08)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKColors
// Size: 0x10 (Inherited: 0x0)
struct FChromaSDKColors {
	struct TArray<struct FLinearColor> Colors; // 0x0(0x10)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKDeviceFrameIndex
// Size: 0x10 (Inherited: 0x0)
struct FChromaSDKDeviceFrameIndex {
	struct TArray<int32_t> FrameIndex; // 0x0(0x10)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKDeviceInfoType
// Size: 0x8 (Inherited: 0x0)
struct FChromaSDKDeviceInfoType {
	enum class EChromaSDKCoreDeviceTypeEnum DeviceType; // 0x0(0x01)
	char pad_1[0x3]; // 0x1(0x03)
	int32_t Connected; // 0x4(0x04)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKEffectResult
// Size: 0x14 (Inherited: 0x0)
struct FChromaSDKEffectResult {
	int32_t Result; // 0x0(0x04)
	struct FChromaSDKGuid EffectId; // 0x4(0x10)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKGuid
// Size: 0x10 (Inherited: 0x0)
struct FChromaSDKGuid {
	char pad_0[0x10]; // 0x0(0x10)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKScene
// Size: 0x10 (Inherited: 0x0)
struct FChromaSDKScene {
	struct TArray<struct FChromaSDKSceneEffect> Effects; // 0x0(0x10)
};

// ScriptStruct ChromaSDKPlugin.ChromaSDKSceneEffect
// Size: 0x38 (Inherited: 0x0)
struct FChromaSDKSceneEffect {
	struct FString Animation; // 0x0(0x10)
	bool State; // 0x10(0x01)
	char pad_11[0x3]; // 0x11(0x03)
	int32_t PrimaryColor; // 0x14(0x04)
	int32_t SecondaryColor; // 0x18(0x04)
	int32_t Speed; // 0x1c(0x04)
	enum class EChromaSDKSceneBlend Blend; // 0x20(0x01)
	enum class EChromaSDKSceneMode Mode; // 0x21(0x01)
	char pad_22[0x6]; // 0x22(0x06)
	struct FChromaSDKDeviceFrameIndex FrameIndex; // 0x28(0x10)
};

// Enum ChromaSDKPlugin.EChromaSDKCoreDeviceTypeEnum
enum class EChromaSDKCoreDeviceTypeEnum : int32 {
	UNASSIGNED_INVALID = 0,
	DEVICE_KEYBOARD = 1,
	DEVICE_MOUSE = 2,
	DEVICE_HEADSET = 3,
	DEVICE_MOUSEPAD = 4,
	DEVICE_KEYPAD = 5,
	DEVICE_SYSTEM = 6,
	DEVICE_SPEAKERS = 7,
	DEVICE_CHROMALINK = 8,
	DEVICE_ALL = 255,
	INVALID = 256,
	EChromaSDKCoreDeviceTypeEnum_MAX = 257
};

// Enum ChromaSDKPlugin.EChromaSDKDevice1DEnum
enum class EChromaSDKDevice1DEnum : uint8 {
	DE_ChromaLink = 0,
	DE_Headset = 1,
	DE_Mousepad = 2,
	DE_MAX = 3
};

// Enum ChromaSDKPlugin.EChromaSDKDevice2DEnum
enum class EChromaSDKDevice2DEnum : uint8 {
	DE_Keyboard = 0,
	DE_Keypad = 1,
	DE_Mouse = 2,
	DE_KeyboardExtended = 3,
	DE_MAX = 4
};

// Enum ChromaSDKPlugin.EChromaSDKDeviceEnum
enum class EChromaSDKDeviceEnum : uint8 {
	DE_ChromaLink = 0,
	DE_Headset = 1,
	DE_Keyboard = 2,
	DE_Keypad = 3,
	DE_Mouse = 4,
	DE_Mousepad = 5,
	DE_KeyboardExtended = 6,
	DE_MAX = 7
};

// Enum ChromaSDKPlugin.EChromaSDKDeviceTypeEnum
enum class EChromaSDKDeviceTypeEnum : uint8 {
	DE_1D = 0,
	DE_2D = 1,
	DE_MAX = 2
};

// Enum ChromaSDKPlugin.EChromaSDKKeyboardKey
enum class EChromaSDKKeyboardKey : uint8 {
	KK_ESC = 0,
	KK_F1 = 1,
	KK_F2 = 2,
	KK_F3 = 3,
	KK_F4 = 4,
	KK_F5 = 5,
	KK_F6 = 6,
	KK_F7 = 7,
	KK_F8 = 8,
	KK_F9 = 9,
	KK_F10 = 10,
	KK_F11 = 11,
	KK_F12 = 12,
	KK_1 = 13,
	KK_2 = 14,
	KK_3 = 15,
	KK_4 = 16,
	KK_5 = 17,
	KK_6 = 18,
	KK_7 = 19,
	KK_8 = 20,
	KK_9 = 21,
	KK_0 = 22,
	KK_A = 23,
	KK_B = 24,
	KK_C = 25,
	KK_D = 26,
	KK_E = 27,
	KK_F = 28,
	KK_G = 29,
	KK_H = 30,
	KK_I = 31,
	KK_J = 32,
	KK_K = 33,
	KK_L = 34,
	KK_M = 35,
	KK_N = 36,
	KK_O = 37,
	KK_P = 38,
	KK_Q = 39,
	KK_R = 40,
	KK_S = 41,
	KK_T = 42,
	KK_U = 43,
	KK_V = 44,
	KK_W = 45,
	KK_X = 46,
	KK_Y = 47,
	KK_Z = 48,
	KK_NUMLOCK = 49,
	KK_NUMPAD0 = 50,
	KK_NUMPAD1 = 51,
	KK_NUMPAD2 = 52,
	KK_NUMPAD3 = 53,
	KK_NUMPAD4 = 54,
	KK_NUMPAD5 = 55,
	KK_NUMPAD6 = 56,
	KK_NUMPAD7 = 57,
	KK_NUMPAD8 = 58,
	KK_NUMPAD9 = 59,
	KK_NUMPAD_DIVIDE = 60,
	KK_NUMPAD_MULTIPLY = 61,
	KK_NUMPAD_SUBTRACT = 62,
	KK_NUMPAD_ADD = 63,
	KK_NUMPAD_ENTER = 64,
	KK_NUMPAD_DECIMAL = 65,
	KK_PRINTSCREEN = 66,
	KK_SCROLL = 67,
	KK_PAUSE = 68,
	KK_INSERT = 69,
	KK_HOME = 70,
	KK_PAGEUP = 71,
	KK_DELETE = 72,
	KK_END = 73,
	KK_PAGEDOWN = 74,
	KK_UP = 75,
	KK_LEFT = 76,
	KK_DOWN = 77,
	KK_RIGHT = 78,
	KK_TAB = 79,
	KK_CAPSLOCK = 80,
	KK_BACKSPACE = 81,
	KK_ENTER = 82,
	KK_LCTRL = 83,
	KK_LWIN = 84,
	KK_LALT = 85,
	KK_SPACE = 86,
	KK_RALT = 87,
	KK_FN = 88,
	KK_RMENU = 89,
	KK_RCTRL = 90,
	KK_LSHIFT = 91,
	KK_RSHIFT = 92,
	KK_MACRO1 = 93,
	KK_MACRO2 = 94,
	KK_MACRO3 = 95,
	KK_MACRO4 = 96,
	KK_MACRO5 = 97,
	KK_OEM_1 = 98,
	KK_OEM_2 = 99,
	KK_OEM_3 = 100,
	KK_OEM_4 = 101,
	KK_OEM_5 = 102,
	KK_OEM_6 = 103,
	KK_OEM_7 = 104,
	KK_OEM_8 = 105,
	KK_OEM_9 = 106,
	KK_OEM_10 = 107,
	KK_OEM_11 = 108,
	KK_EUR_1 = 109,
	KK_EUR_2 = 110,
	KK_JPN_1 = 111,
	KK_JPN_2 = 112,
	KK_JPN_3 = 113,
	KK_JPN_4 = 114,
	KK_JPN_5 = 115,
	KK_KOR_1 = 116,
	KK_KOR_2 = 117,
	KK_KOR_3 = 118,
	KK_KOR_4 = 119,
	KK_KOR_5 = 120,
	KK_KOR_6 = 121,
	KK_KOR_7 = 122,
	KK_LOGO = 123,
	KK_INVALID = 124,
	KK_MAX = 125
};

// Enum ChromaSDKPlugin.EChromaSDKMouseLed
enum class EChromaSDKMouseLed : uint8 {
	ML_SCROLLWHEEL = 0,
	ML_LOGO = 1,
	ML_BACKLIGHT = 2,
	ML_LEFT_SIDE1 = 3,
	ML_LEFT_SIDE2 = 4,
	ML_LEFT_SIDE3 = 5,
	ML_LEFT_SIDE4 = 6,
	ML_LEFT_SIDE5 = 7,
	ML_LEFT_SIDE6 = 8,
	ML_LEFT_SIDE7 = 9,
	ML_BOTTOM1 = 10,
	ML_BOTTOM2 = 11,
	ML_BOTTOM3 = 12,
	ML_BOTTOM4 = 13,
	ML_BOTTOM5 = 14,
	ML_RIGHT_SIDE1 = 15,
	ML_RIGHT_SIDE2 = 16,
	ML_RIGHT_SIDE3 = 17,
	ML_RIGHT_SIDE4 = 18,
	ML_RIGHT_SIDE5 = 19,
	ML_RIGHT_SIDE6 = 20,
	ML_RIGHT_SIDE7 = 21,
	ML_MAX = 22
};

// Enum ChromaSDKPlugin.EChromaSDKSceneBlend
enum class EChromaSDKSceneBlend : uint8 {
	SB_None = 0,
	SB_Invert = 1,
	SB_Threshold = 2,
	SB_Lerp = 3,
	SB_MAX = 4
};

// Enum ChromaSDKPlugin.EChromaSDKSceneMode
enum class EChromaSDKSceneMode : uint8 {
	SM_Replace = 0,
	SM_Max = 1,
	SM_Min = 2,
	SM_Average = 3,
	SM_Multiply = 4,
	SM_Add = 5,
	SM_Subtract = 6
};

// Enum ChromaSDKPlugin.EChromaSDKStreamStatusEnum
enum class EChromaSDKStreamStatusEnum : uint8 {
	READY = 0,
	AUTHORIZING = 1,
	BROADCASTING = 2,
	WATCHING = 3,
	NOT_AUTHORIZED = 4,
	BROADCAST_DUPLICATE = 5,
	SERVICE_OFFLINE = 6,
	EChromaSDKStreamStatusEnum_MAX = 7
};

